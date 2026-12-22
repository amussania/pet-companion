package app.petcompanion.flow

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import androidx.annotation.RequiresApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.IOException

/** How much smaller to read a photo so its longer side is close to [limit]. A power of two. */
fun sampleFor(
    width: Int,
    height: Int,
    limit: Int,
): Int {
    var sample = 1
    while (maxOf(width, height) / (sample * 2) >= limit) sample *= 2
    return sample
}

/**
 * Reads the one photo the person picked and makes a fresh JPEG of it, right way up. Making a new
 * file leaves out everything hidden in the old one, such as where the photo was taken.
 */
class PhotoReader(
    private val context: Context,
) {
    /** The JPEG, or null if the photo could not be opened. */
    suspend fun read(photo: Uri): ByteArray? =
        withContext(Dispatchers.IO) {
            try {
                (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) decode(photo) else decodeOld(photo))?.let(::toJpeg)
            } catch (_: IOException) {
                null
            } catch (_: SecurityException) {
                null
            }
        }

    @RequiresApi(Build.VERSION_CODES.P)
    private fun decode(photo: Uri): Bitmap =
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, photo)) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetSampleSize(sampleFor(info.size.width, info.size.height, LONG_SIDE))
        }

    private fun decodeOld(photo: Uri): Bitmap? {
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        context.contentResolver.openInputStream(photo)?.use { BitmapFactory.decodeStream(it, null, size) }
        if (size.outWidth <= 0) return null
        val options = BitmapFactory.Options()
        options.inSampleSize = sampleFor(size.outWidth, size.outHeight, LONG_SIDE)
        val picture = context.contentResolver.openInputStream(photo)?.use { BitmapFactory.decodeStream(it, null, options) }
        val turn = context.contentResolver.openInputStream(photo)?.use { degrees(ExifInterface(it)) } ?: 0f
        if (picture == null || turn == 0f) return picture
        val upright = Matrix().apply { postRotate(turn) }
        return Bitmap.createBitmap(picture, 0, 0, picture.width, picture.height, upright, true)
    }

    private fun degrees(exif: ExifInterface): Float =
        when (exif.getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> 0f
        }

    private fun toJpeg(picture: Bitmap): ByteArray {
        val out = ByteArrayOutputStream()
        picture.compress(Bitmap.CompressFormat.JPEG, 90, out)
        return out.toByteArray()
    }

    private companion object {
        const val LONG_SIDE = 1_536
    }
}

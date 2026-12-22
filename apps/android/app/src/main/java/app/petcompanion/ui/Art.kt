package app.petcompanion.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import app.petcompanion.flow.sampleFor
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val ART_SIDE = 512

/** Reads the pet's painting at about the size it is drawn, or null to use the plain shape. */
suspend fun loadArt(path: String?): Bitmap? =
    withContext(Dispatchers.IO) {
        if (path == null) {
            null
        } else {
            val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, size)
            val options = BitmapFactory.Options()
            options.inSampleSize = sampleFor(size.outWidth, size.outHeight, ART_SIDE)
            BitmapFactory.decodeFile(path, options)
        }
    }

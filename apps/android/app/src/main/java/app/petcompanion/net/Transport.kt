package app.petcompanion.net

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL

/** One request. [token] is the session token, sent only when it is set. */
class HttpCall(
    val method: String,
    val url: String,
    val token: String? = null,
    val contentType: String? = null,
    val body: ByteArray? = null,
)

/** One answer. */
class HttpAnswer(
    val status: Int,
    val body: ByteArray,
)

/** Sends requests. A small interface, so tests need no network. */
fun interface Transport {
    /** Blocks until answered. Throws [IOException] when there is no connection. */
    fun send(call: HttpCall): HttpAnswer
}

/** The real transport: HTTPS only, no redirects, and a limit on how much it reads. */
class HttpsTransport : Transport {
    override fun send(call: HttpCall): HttpAnswer {
        if (!call.url.startsWith("https://")) throw IOException("only https is allowed")
        val connection = URL(call.url).openConnection() as HttpURLConnection
        try {
            connection.requestMethod = call.method
            connection.connectTimeout = CONNECT_MILLIS
            connection.readTimeout = READ_MILLIS
            connection.instanceFollowRedirects = false
            connection.useCaches = false
            call.token?.let { connection.setRequestProperty("Authorization", "Bearer $it") }
            call.contentType?.let { connection.setRequestProperty("Content-Type", it) }
            call.body?.let { bytes ->
                connection.doOutput = true
                connection.setFixedLengthStreamingMode(bytes.size)
                connection.outputStream.use { it.write(bytes) }
            }
            val status = connection.responseCode
            val stream = if (status >= FIRST_ERROR) connection.errorStream else connection.inputStream
            return HttpAnswer(status, stream?.use { readUpTo(it, MAX_ANSWER_BYTES) } ?: ByteArray(0))
        } finally {
            connection.disconnect()
        }
    }

    private companion object {
        const val CONNECT_MILLIS = 15_000
        const val READ_MILLIS = 30_000
        const val FIRST_ERROR = 400
        const val MAX_ANSWER_BYTES = 20 * 1024 * 1024
    }
}

/** Reads a whole stream, or throws [IOException] if it is longer than [limit]. */
fun readUpTo(
    stream: InputStream,
    limit: Int,
): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(16 * 1024)
    var count = stream.read(buffer)
    while (count >= 0) {
        if (out.size() + count > limit) throw IOException("longer than $limit bytes")
        out.write(buffer, 0, count)
        count = stream.read(buffer)
    }
    return out.toByteArray()
}

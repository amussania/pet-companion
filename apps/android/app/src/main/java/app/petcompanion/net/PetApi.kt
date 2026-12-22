package app.petcompanion.net

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException

/** What came back from the backend. */
sealed interface Reply<out T> {
    /** It worked. */
    data class Ok<T>(
        val value: T,
    ) : Reply<T>

    /** The backend said no. [message] is its own kind line from docs/copy, or empty. */
    data class Refused(
        val status: Int,
        val code: String,
        val message: String,
    ) : Reply<Nothing>

    /** There was no usable answer. */
    data object Offline : Reply<Nothing>
}

/** What the age gate said. */
data class AgeAnswer(
    val needsParent: Boolean,
    val open: Boolean,
)

/** Proof, for sign-up, that a parent was asked. */
data class ConsentClaim(
    val requestId: String,
    val secret: String,
)

/** A painting job as the studio reports it. */
data class PaintingJob(
    val id: String,
    val status: String,
    val template: String?,
    val artUrl: String?,
    val message: String,
    val fixes: String?,
    val canRetry: Boolean,
)

/**
 * The app's only way to the backend. It never talks to an AI provider and holds no key: photos
 * go to our own studio, which does the painting.
 */
class PetApi(
    baseUrl: String,
    private val transport: Transport,
    private val token: () -> String?,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    private val base = baseUrl.trimEnd('/')

    /** Asks whether someone born on [birthDate] (yyyy-mm-dd) can sign up, and how. */
    suspend fun ageGate(birthDate: String): Reply<AgeAnswer> =
        json("POST", "/v1/age-gate", JSONObject().put("birth_date", birthDate)) {
            AgeAnswer(it.getBoolean("parental_consent_required"), it.getBoolean("signup_open"))
        }

    /** Emails a parent (rule 11). */
    suspend fun askParent(email: String): Reply<ConsentClaim> =
        json("POST", "/v1/parental-consent/requests", JSONObject().put("parent_email", email)) {
            ConsentClaim(it.getString("request_id"), it.getString("claim_secret"))
        }

    /** Creates an account and returns its session token. */
    suspend fun signUp(
        email: String,
        password: String,
        birthDate: String,
        consent: ConsentClaim?,
    ): Reply<String> {
        val body = JSONObject().put("email", email).put("password", password)
        body.put("birth_date", birthDate)
        if (consent != null) {
            val claim = JSONObject().put("request_id", consent.requestId)
            body.put("parental_consent", claim.put("claim_secret", consent.secret))
        }
        return json("POST", "/v1/accounts", body) { it.getString("token") }
    }

    /** Signs in and returns the session token. */
    suspend fun signIn(
        email: String,
        password: String,
    ): Reply<String> =
        json("POST", "/v1/sessions", JSONObject().put("email", email).put("password", password)) {
            it.getString("token")
        }

    /** Ends this session. */
    suspend fun signOut(): Reply<Unit> = call("DELETE", "/v1/sessions/current") { }

    /** Everything the backend stores about the account, as it sent it. */
    suspend fun exportAccount(): Reply<ByteArray> = call("GET", "/v1/account/export") { it }

    /** Deletes the account for good (rule 10). */
    suspend fun deleteAccount(password: String): Reply<Unit> =
        call("DELETE", "/v1/account", JSON, JSONObject().put("password", password).toString().toByteArray()) { }

    /** Uploads a JPEG and returns the photo's id. */
    suspend fun uploadPhoto(
        petId: String,
        mode: String,
        jpeg: ByteArray,
    ): Reply<String> =
        call("POST", "/v1/studio/pets/$petId/photos?mode=$mode", "image/jpeg", jpeg) {
            JSONObject(String(it)).getString("photo_id")
        }

    /** Starts the first painting and returns the job's id. */
    suspend fun startPainting(
        petId: String,
        photoId: String,
        mode: String,
        species: String,
        size: String?,
    ): Reply<String> {
        val body = JSONObject().put("photo_id", photoId).put("mode", mode)
        body.put("species", species)
        if (size != null) body.put("size", size)
        return json("POST", "/v1/studio/pets/$petId/paintings", body) { it.getString("job_id") }
    }

    /** How a painting is getting on. */
    suspend fun painting(jobId: String): Reply<PaintingJob> = json("GET", "/v1/studio/jobs/$jobId", null, ::readJob)

    /** "Does this look like them?" Yes. Returns the line to show. */
    suspend fun looksRight(jobId: String): Reply<String> =
        json("POST", "/v1/studio/jobs/$jobId/answer", JSONObject().put("answer", "looks_right")) {
            it.getString("message")
        }

    /** Paints again with [tweaks] (field to choice) and returns the new job's id. */
    suspend fun repaint(
        jobId: String,
        tweaks: Map<String, String>,
    ): Reply<String> {
        val body = JSONObject().put("answer", "repaint").put("tweaks", JSONObject(tweaks))
        return json("POST", "/v1/studio/jobs/$jobId/answer", body) { it.getString("new_job_id") }
    }

    /** Keeps this painting and saves [fixes] with it. Always free, as often as the person likes. */
    suspend fun adjust(
        jobId: String,
        fixes: Map<String, String>,
    ): Reply<Unit> {
        val body = JSONObject().put("answer", "adjust").put("adjustments", JSONObject(fixes))
        return json("POST", "/v1/studio/jobs/$jobId/answer", body) { }
    }

    /** Deletes a photo from our side. */
    suspend fun deletePhoto(photoId: String): Reply<Unit> = call("DELETE", "/v1/studio/photos/$photoId") { }

    /** Deletes a painting from our side. */
    suspend fun deletePainting(jobId: String): Reply<Unit> = call("DELETE", "/v1/studio/jobs/$jobId") { }

    /** Tries a painting that did not work again. */
    suspend fun retry(jobId: String): Reply<Unit> = call("POST", "/v1/studio/jobs/$jobId/retry") { }

    /** Fetches a painting from its short-lived signed link. The session token is never sent there. */
    suspend fun download(url: String): Reply<ByteArray> = exchange(HttpCall("GET", url)) { it }

    private suspend fun <T> json(
        method: String,
        path: String,
        body: JSONObject?,
        read: (JSONObject) -> T,
    ): Reply<T> = call(method, path, body?.let { JSON }, body?.toString()?.toByteArray()) { read(JSONObject(String(it))) }

    private suspend fun <T> call(
        method: String,
        path: String,
        contentType: String? = null,
        body: ByteArray? = null,
        read: (ByteArray) -> T,
    ): Reply<T> {
        if (base.isEmpty()) return Reply.Offline
        return exchange(HttpCall(method, base + path, token(), contentType, body), read)
    }

    private suspend fun <T> exchange(
        call: HttpCall,
        read: (ByteArray) -> T,
    ): Reply<T> =
        withContext(io) {
            try {
                val answer = transport.send(call)
                if (answer.status in 200..299) Reply.Ok(read(answer.body)) else refusal(answer)
            } catch (_: IOException) {
                Reply.Offline
            } catch (_: JSONException) {
                Reply.Offline
            }
        }

    private fun refusal(answer: HttpAnswer): Reply.Refused {
        val error =
            try {
                JSONObject(String(answer.body)).optJSONObject("error")
            } catch (_: JSONException) {
                null
            }
        return Reply.Refused(answer.status, error?.optString("code").orEmpty(), error?.optString("message").orEmpty())
    }

    private fun readJob(job: JSONObject): PaintingJob =
        PaintingJob(
            id = job.getString("job_id"),
            status = job.getString("status"),
            template = job.text("template"),
            artUrl = job.text("art_url"),
            message = job.getString("message"),
            fixes = job.text("fixes"),
            canRetry = job.optBoolean("can_retry"),
        )

    private fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)

    private companion object {
        const val JSON = "application/json"
    }
}

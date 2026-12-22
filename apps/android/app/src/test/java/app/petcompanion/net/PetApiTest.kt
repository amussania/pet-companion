package app.petcompanion.net

import app.petcompanion.FakeTransport
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.IOException

class PetApiTest {
    private fun api(
        transport: Transport,
        base: String = "https://api.example/",
    ) = PetApi(base, transport, { "secret-token" }, Dispatchers.Unconfined)

    private fun body(call: HttpCall): JSONObject = JSONObject(String(call.body ?: ByteArray(0)))

    @Test
    fun theAgeGateAnswerIsRead() =
        runBlocking {
            val net = FakeTransport(200 to """{"band":"minor","parental_consent_required":true,"signup_open":false}""")
            assertEquals(Reply.Ok(AgeAnswer(needsParent = true, open = false)), api(net).ageGate("2012-04-01"))
            assertEquals("https://api.example/v1/age-gate", net.calls[0].url)
            assertEquals("2012-04-01", body(net.calls[0]).getString("birth_date"))
        }

    /** Android's own JSONObject has no public keySet. */
    private fun namesIn(json: JSONObject): Set<String> = json.keys().asSequence().toSet()

    /** The backend refuses unknown fields, so consent is sent only when there is one. */
    @Test
    fun signUpSendsOnlyWhatTheBackendKnows() =
        runBlocking {
            val net = FakeTransport(201 to """{"token":"t"}""", 201 to """{"token":"t"}""")
            api(net).signUp("a@b.example", "a long password", "1990-01-01", null)
            assertEquals(setOf("email", "password", "birth_date"), namesIn(body(net.calls[0])))
            api(net).signUp("a@b.example", "a long password", "2012-01-01", ConsentClaim("id", "claim"))
            val consent = body(net.calls[1]).getJSONObject("parental_consent")
            assertEquals(setOf("request_id", "claim_secret"), namesIn(consent))
        }

    @Test
    fun aRefusalKeepsTheBackendsKindWords() =
        runBlocking {
            val net = FakeTransport(503 to """{"error":{"code":"unavailable","message":"Later."}}""", 502 to "<html>")
            assertEquals(Reply.Refused(503, "unavailable", "Later."), api(net).signIn("a", "b"))
            assertEquals(Reply.Refused(502, "", ""), api(net).signIn("a", "b"))
        }

    @Test
    fun noConnectionNoAddressOrNonsenseIsOffline() =
        runBlocking {
            val broken = Transport { throw IOException("no route") }
            assertEquals(Reply.Offline, api(broken).signOut())
            assertEquals(Reply.Offline, api(FakeTransport(200 to "not json")).painting("j"))
            val unused = FakeTransport()
            assertEquals(Reply.Offline, api(unused, base = "").ageGate("1990-01-01"))
            assertTrue(unused.calls.isEmpty())
        }

    /** The signed link goes to storage, so our session token must not travel with it. */
    @Test
    fun theSessionTokenIsNeverSentToASignedLink() =
        runBlocking {
            val net = FakeTransport(200 to "art", 204 to "")
            api(net).download("https://storage.example/x?signature=y")
            assertNull(net.calls[0].token)
            api(net).retry("j")
            assertEquals("secret-token", net.calls[1].token)
        }

    @Test
    fun aPaintingJobIsReadWithItsEmptyFields() =
        runBlocking {
            val job = """{"job_id":"j","status":"queued","template":null,"art_url":null,"message":"m","fixes":null}"""
            val expected = Reply.Ok(PaintingJob("j", "queued", null, null, "m", null, false))
            assertEquals(expected, api(FakeTransport(200 to job)).painting("j"))
        }

    @Test
    fun onlyHttpsIsEverUsed() {
        try {
            HttpsTransport().send(HttpCall("GET", "http://api.example/v1/health"))
            fail("plain http must be refused")
        } catch (e: IOException) {
            assertTrue(e.message.orEmpty().contains("https"))
        }
    }

    @Test
    fun aVeryLongAnswerIsCutOff() {
        assertArrayEquals(ByteArray(10), readUpTo(ByteArrayInputStream(ByteArray(10)), 10))
        try {
            readUpTo(ByteArrayInputStream(ByteArray(11)), 10)
            fail("too long must be refused")
        } catch (e: IOException) {
            assertTrue(e.message.orEmpty().contains("10"))
        }
    }
}

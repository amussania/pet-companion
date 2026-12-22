package app.petcompanion.flow

import app.petcompanion.R
import app.petcompanion.net.ConsentClaim
import app.petcompanion.net.PetApi
import app.petcompanion.net.Reply
import app.petcompanion.session.SessionStore
import org.json.JSONException
import org.json.JSONObject
import java.time.DateTimeException
import java.time.LocalDate

/** A birth date as the backend wants it, or null if it is not a real past date. */
fun birthDate(
    day: String,
    month: String,
    year: String,
    today: LocalDate,
): String? {
    val numbers = listOf(year, month, day).map { it.trim().toIntOrNull() ?: return null }
    return try {
        val date = LocalDate.of(numbers[0], numbers[1], numbers[2])
        if (date.isAfter(today) || date.year < 1900) null else date.toString()
    } catch (_: DateTimeException) {
        null
    }
}

/** What has to outlive the app while a parent answers: only the birth date and the claim. */
fun packConsent(draft: Draft): String? {
    val consent = draft.consent ?: return null
    val kept = JSONObject().put("birth_date", draft.birthDate).put("request_id", consent.requestId)
    return kept.put("claim_secret", consent.secret).toString()
}

/** The sign-up that was waiting for a parent, or null if there is none. */
fun waitingDraft(kept: String?): Draft? {
    if (kept == null) return null
    return try {
        val was = JSONObject(kept)
        val consent = ConsentClaim(was.getString("request_id"), was.getString("claim_secret"))
        Draft(birthDate = was.getString("birth_date"), consent = consent)
    } catch (_: JSONException) {
        null
    }
}

/** Sign-up and sign-in. The age gate always comes before an account (rule 11). */
class AccountModel(
    private val ui: UiStore,
    private val api: PetApi,
    private val session: SessionStore,
) {
    /** Checks the birth date with the backend, which alone decides who may sign up. */
    fun checkAge(birthDate: String?) {
        if (birthDate == null) {
            ui.say(Note.Line(R.string.app_age_invalid))
            return
        }
        ui.run {
            val reply = api.ageGate(birthDate)
            if (reply is Reply.Ok) {
                session.waitingConsent = null
                ui.change { it.copy(draft = it.draft.copy(birthDate = birthDate, consent = null)) }
                ui.go(
                    when {
                        !reply.value.open -> Screen.MinorClosed
                        reply.value.needsParent -> Screen.Parent
                        else -> Screen.Account(signIn = false)
                    },
                )
            } else {
                ui.explain(reply)
            }
        }
    }

    /**
     * Emails a parent. Until a mail sender and an identity check exist, production answers
     * "unavailable": then no account can be made and nothing is kept (docs/OPEN_QUESTIONS.md).
     */
    fun askParent(email: String) {
        ui.run {
            when (val reply = api.askParent(email.trim())) {
                is Reply.Ok -> {
                    ui.change { it.copy(draft = it.draft.copy(consent = reply.value)) }
                    session.waitingConsent = packConsent(ui.now.draft)
                    ui.say(Note.Line(R.string.app_parent_sent))
                }

                is Reply.Refused -> {
                    val closed = reply.code == "unavailable"
                    if (closed) ui.say(Note.Line(R.string.app_parent_unavailable)) else ui.explain(reply)
                }

                is Reply.Offline -> {
                    ui.explain(reply)
                }
            }
        }
    }

    /** Creates the account. */
    fun signUp(
        email: String,
        password: String,
    ) {
        val draft = ui.now.draft
        ui.run { finish(api.signUp(email.trim(), password, draft.birthDate, draft.consent), Screen.Mode) }
    }

    /** Signs in to an account that already exists. */
    fun signIn(
        email: String,
        password: String,
    ) {
        val then = (ui.now.screen as? Screen.Account)?.then
        ui.run { finish(api.signIn(email.trim(), password), then ?: Screen.Mode) }
    }

    private fun finish(
        reply: Reply<String>,
        next: Screen,
    ) {
        if (reply is Reply.Ok) {
            session.save(reply.value)
            session.waitingConsent = null
            ui.change { it.copy(signedIn = true) }
            ui.go(next)
        } else {
            ui.explain(reply)
        }
    }
}

package app.petcompanion.session

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Keeps the session token, and the few things that must survive the app closing. */
interface SessionStore {
    /** The session token, or null when signed out. */
    val token: String?

    /** What a waiting under-18 sign-up needs once the parent has answered (rule 11), or null. */
    var waitingConsent: String?

    /** True when everything is to be removed but this phone's files are not all removed yet. */
    var eraseDue: Boolean

    /** Keeps a new session token. */
    fun save(token: String)

    /** Forgets everything here. */
    fun clear()
}

/** Keeps its secrets encrypted with a key that never leaves the Android Keystore. */
class KeystoreSessionStore(
    context: Context,
) : SessionStore {
    private val prefs = context.getSharedPreferences("session", Context.MODE_PRIVATE)

    override val token: String?
        get() = unsaved ?: prefs.getString(TOKEN, null)?.let(::unseal)

    /** The token when this phone's Keystore would not take it: it then lasts until the app closes. */
    @Volatile
    private var unsaved: String? = null

    override var waitingConsent: String?
        get() = prefs.getString(CONSENT, null)?.let(::unseal)
        set(value) {
            prefs.edit().putString(CONSENT, value?.let(::seal)).commit()
        }

    override var eraseDue: Boolean
        get() = prefs.getBoolean(ERASE_DUE, false)
        set(value) {
            // commit, not apply: this must survive the app closing a moment later.
            prefs.edit().putBoolean(ERASE_DUE, value).commit()
        }

    override fun save(token: String) {
        val sealed = seal(token)
        unsaved = if (sealed == null) token else null
        prefs.edit().putString(TOKEN, sealed).commit()
    }

    override fun clear() {
        unsaved = null
        prefs.edit().clear().commit()
    }

    /** Encrypts [secret]. If the key is damaged, once more with a new one. Null if the phone cannot. */
    private fun seal(secret: String): String? =
        attempt { sealOnce(secret) } ?: attempt {
            keys().deleteEntry(ALIAS)
            sealOnce(secret)
        }

    private fun sealOnce(secret: String): String {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        return Base64.encodeToString(cipher.iv + cipher.doFinal(secret.toByteArray()), Base64.NO_WRAP)
    }

    /** An unreadable token means signed out; the person simply signs in again. */
    private fun unseal(saved: String): String? =
        attempt {
            val sealed = Base64.decode(saved, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES))
            String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
        }

    /** Keystore faults differ from phone to phone. None of them may close the app. */
    private fun attempt(work: () -> String): String? =
        try {
            work()
        } catch (_: GeneralSecurityException) {
            null
        } catch (_: ProviderException) {
            null
        } catch (_: IOException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }

    private fun keys(): KeyStore {
        val store = KeyStore.getInstance(KEYSTORE)
        store.load(null)
        return store
    }

    private fun key(): SecretKey {
        (keys().getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder(ALIAS, purposes)
        spec.setBlockModes(KeyProperties.BLOCK_MODE_GCM)
        spec.setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
        generator.init(spec.build())
        return generator.generateKey()
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val ALIAS = "session"
        const val CIPHER = "AES/GCM/NoPadding"
        const val TAG_BITS = 128
        const val IV_BYTES = 12
        const val TOKEN = "token"
        const val CONSENT = "waiting_consent"
        const val ERASE_DUE = "erase_due"
    }
}

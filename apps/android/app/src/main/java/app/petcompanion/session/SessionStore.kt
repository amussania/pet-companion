package app.petcompanion.session

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Keeps the session token, and whether this phone still has files to remove after a deletion. */
interface SessionStore {
    /** The session token, or null when signed out. */
    val token: String?

    /** True when the account is deleted but this phone's files are not all removed yet. */
    var eraseDue: Boolean

    /** Keeps a new session token. */
    fun save(token: String)

    /** Forgets everything here. */
    fun clear()
}

/** Keeps the token encrypted with a key that never leaves the Android Keystore. */
class KeystoreSessionStore(
    context: Context,
) : SessionStore {
    private val prefs = context.getSharedPreferences("session", Context.MODE_PRIVATE)

    override val token: String?
        get() = prefs.getString(TOKEN, null)?.let(::decrypt)

    override var eraseDue: Boolean
        get() = prefs.getBoolean(ERASE_DUE, false)
        set(value) {
            // commit, not apply: this must survive the app closing a moment later.
            prefs.edit().putBoolean(ERASE_DUE, value).commit()
        }

    override fun save(token: String) {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(token.toByteArray())
        prefs.edit().putString(TOKEN, Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }

    override fun clear() {
        prefs.edit().clear().commit()
    }

    /** An unreadable token means signed out; the person simply signs in again. */
    private fun decrypt(saved: String): String? =
        try {
            val sealed = Base64.decode(saved, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES))
            String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
        } catch (_: GeneralSecurityException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE)
        store.load(null)
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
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
        const val ERASE_DUE = "erase_due"
    }
}

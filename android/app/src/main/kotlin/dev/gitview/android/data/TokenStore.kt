package dev.gitview.android.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

// Keeps the GitHub sign-in encrypted with a key the Android Keystore holds, the way the desktop
// app keeps it in Windows Credential Manager rather than in its settings.
class TokenStore(context: Context) {
	private val prefs = context.getSharedPreferences("sign_in", Context.MODE_PRIVATE)

	fun load(): String? {
		val stored = prefs.getString(TOKEN, null) ?: return null
		return try {
			val (iv, data) = stored.split(':').map { Base64.decode(it, Base64.NO_WRAP) }
			val cipher = Cipher.getInstance(TRANSFORMATION)
			cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, iv))
			String(cipher.doFinal(data), Charsets.UTF_8)
		} catch (_: Exception) {
			// A key lost with a restored backup or a changed lock screen can't read it; sign in again.
			clear()
			null
		}
	}

	fun save(token: String) {
		val cipher = Cipher.getInstance(TRANSFORMATION)
		cipher.init(Cipher.ENCRYPT_MODE, key())
		val data = cipher.doFinal(token.toByteArray(Charsets.UTF_8))
		val encoded = listOf(cipher.iv, data).joinToString(":") { Base64.encodeToString(it, Base64.NO_WRAP) }
		prefs.edit { putString(TOKEN, encoded) }
	}

	fun clear() {
		prefs.edit { remove(TOKEN) }
	}

	private fun key(): SecretKey {
		val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
		(store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
		val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
		generator.init(
			KeyGenParameterSpec
				.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
				.setBlockModes(KeyProperties.BLOCK_MODE_GCM)
				.setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
				.build()
		)
		return generator.generateKey()
	}

	private companion object {
		const val KEYSTORE = "AndroidKeyStore"
		const val ALIAS = "gitview_sign_in"
		const val TOKEN = "token"
		const val TRANSFORMATION = "AES/GCM/NoPadding"
		const val TAG_BITS = 128
	}
}

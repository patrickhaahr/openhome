package com.patrickhaahr.openhome.phone

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

internal class SealedApiKey(val ciphertext: ByteArray, val iv: ByteArray)

internal class ApiKeyCipher {
    fun seal(apiKey: String): SealedApiKey? = unlessKeystoreFails {
        init(Cipher.ENCRYPT_MODE, loadOrCreateKey())
        SealedApiKey(doFinal(apiKey.toByteArray()), iv)
    }

    fun open(sealed: SealedApiKey): String? = unlessKeystoreFails {
        init(Cipher.DECRYPT_MODE, loadOrCreateKey(), GCMParameterSpec(TAG_BITS, sealed.iv))
        doFinal(sealed.ciphertext).decodeToString()
    }

    private fun <T> unlessKeystoreFails(use: Cipher.() -> T): T? =
        try {
            Cipher.getInstance(TRANSFORMATION).use()
        } catch (_: GeneralSecurityException) {
            null
        } catch (_: ProviderException) {
            null
        }

    private fun loadOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (keyStore.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val KEY_ALIAS = "openhome.api_key"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val TAG_BITS = 128
    }
}

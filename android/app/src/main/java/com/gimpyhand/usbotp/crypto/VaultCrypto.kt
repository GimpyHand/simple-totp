package com.gimpyhand.usbotp.crypto

import com.gimpyhand.usbotp.model.Vault
import com.lambdapioneer.argon2kt.Argon2Kt
import com.lambdapioneer.argon2kt.Argon2Mode
import kotlinx.serialization.json.Json
import org.bouncycastle.crypto.modes.ChaCha20Poly1305
import org.bouncycastle.crypto.params.AEADParameters
import org.bouncycastle.crypto.params.KeyParameter
import java.nio.charset.StandardCharsets

object VaultCrypto {
    private val magic = byteArrayOf('O'.code.toByte(), 'T'.code.toByte(), 'P'.code.toByte(), 'V'.code.toByte())
    private const val version: Byte = 1
    private const val saltLen = 16
    private const val nonceLen = 12
    private const val memoryKiB = 19 * 1024
    private const val iterations = 2
    private const val parallelism = 1
    private const val keyLen = 32

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    private val argon2 = Argon2Kt()

    fun decryptVault(data: ByteArray, password: String): Vault {
        require(data.size >= 4 + 1 + saltLen + nonceLen + 16) { "Invalid vault file" }
        require(data.copyOfRange(0, 4).contentEquals(magic)) { "Invalid vault format" }
        require(data[4] == version) { "Unsupported vault version" }

        val salt = data.copyOfRange(5, 5 + saltLen)
        val nonce = data.copyOfRange(5 + saltLen, 5 + saltLen + nonceLen)
        val ciphertext = data.copyOfRange(5 + saltLen + nonceLen, data.size)

        val key = deriveKey(password, salt)
        val plaintext = decryptAead(key, nonce, ciphertext)
        return json.decodeFromString(Vault.serializer(), plaintext.decodeToString())
    }

    private fun deriveKey(password: String, salt: ByteArray): ByteArray {
        return argon2.hash(
            mode = Argon2Mode.ARGON2_ID,
            password = password.toByteArray(StandardCharsets.UTF_8),
            salt = salt,
            tCostInIterations = iterations,
            mCostInKibibyte = memoryKiB,
            parallelism = parallelism,
            hashLengthInBytes = keyLen,
        ).rawHashAsByteArray()
    }

    private fun decryptAead(key: ByteArray, nonce: ByteArray, ciphertext: ByteArray): ByteArray {
        val cipher = ChaCha20Poly1305()
        cipher.init(
            false,
            AEADParameters(KeyParameter(key), 128, nonce),
        )
        val output = ByteArray(cipher.getOutputSize(ciphertext.size))
        var len = cipher.processBytes(ciphertext, 0, ciphertext.size, output, 0)
        len += cipher.doFinal(output, len)
        return output.copyOf(len)
    }
}

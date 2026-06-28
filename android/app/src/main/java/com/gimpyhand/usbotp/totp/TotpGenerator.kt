package com.gimpyhand.usbotp.totp

import com.eatthepath.otp.TimeBasedOneTimePasswordGenerator
import com.gimpyhand.usbotp.model.OtpAlgorithm
import com.gimpyhand.usbotp.model.VaultEntry
import org.apache.commons.codec.binary.Base32
import java.time.Duration
import java.time.Instant
import javax.crypto.spec.SecretKeySpec

data class TotpCode(
    val code: String,
    val remainingSeconds: Long,
    val period: Long,
)

object TotpGenerator {
    fun normalizeBase32Secret(secret: String): String =
        secret.filterNot { it.isWhitespace() }.uppercase()

    fun generateCode(entry: VaultEntry, now: Instant = Instant.now()): TotpCode {
        val secretBytes = Base32().decode(normalizeBase32Secret(entry.secret))
        val algorithmName = when (entry.algorithm) {
            OtpAlgorithm.SHA1 -> "HmacSHA1"
            OtpAlgorithm.SHA256 -> "HmacSHA256"
            OtpAlgorithm.SHA512 -> "HmacSHA512"
        }
        val secretKey = SecretKeySpec(secretBytes, algorithmName)
        val generator = TimeBasedOneTimePasswordGenerator(
            Duration.ofSeconds(entry.period),
            entry.digits,
            algorithmName,
        )
        val epochSeconds = now.epochSecond
        val code = generator.generateOneTimePasswordString(secretKey, now)
        val remaining = entry.period - (epochSeconds % entry.period)
        return TotpCode(
            code = code,
            remainingSeconds = remaining,
            period = entry.period,
        )
    }
}

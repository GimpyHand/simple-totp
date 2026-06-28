package com.gimpyhand.usbotp.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.util.UUID

@Serializable
enum class OtpAlgorithm {
    @SerialName("SHA1")
    SHA1,

    @SerialName("SHA256")
    SHA256,

    @SerialName("SHA512")
    SHA512,
}

@Serializable
data class VaultEntry(
    val id: String,
    val name: String,
    val issuer: String = "",
    val secret: String,
    val algorithm: OtpAlgorithm = OtpAlgorithm.SHA1,
    val digits: Int = 6,
    val period: Long = 30,
) {
    fun primaryLabel(): String = issuer.ifEmpty { name }

    fun secondaryLabel(): String? =
        if (issuer.isNotEmpty() && name.isNotEmpty()) name else null

    fun displayName(): String =
        secondaryLabel()?.let { "${primaryLabel()} ($it)" } ?: primaryLabel()

    fun matchesQuery(query: String): Boolean {
        if (query.isBlank()) return true
        val q = query.lowercase()
        return name.lowercase().contains(q) ||
            issuer.lowercase().contains(q) ||
            primaryLabel().lowercase().contains(q) ||
            displayName().lowercase().contains(q)
    }
}

@Serializable
data class Vault(
    val version: Int = 1,
    val entries: List<VaultEntry> = emptyList(),
)

fun parseEntryId(raw: String): UUID = UUID.fromString(raw)

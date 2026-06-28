package com.gimpyhand.usbotp.vault

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import com.gimpyhand.usbotp.crypto.VaultCrypto
import com.gimpyhand.usbotp.model.Vault
import java.io.IOException

class VaultAccess(
    private val context: Context,
) {
    private var packageRootUri: Uri? = null
    private var vaultFileUri: Uri? = null

    val isConnected: Boolean
        get() = packageRootUri != null && vaultFileUri != null

    fun connectPackageRoot(treeUri: Uri) {
        val root = DocumentFile.fromTreeUri(context, treeUri)
            ?: throw IOException("Cannot open selected folder")

        val vaultDir = root.findFile("vault")
            ?: throw IOException("No vault/ folder in selected directory")
        val vaultFile = vaultDir.findFile("vault.enc")
            ?: throw IOException("No vault/vault.enc in selected directory")

        packageRootUri = treeUri
        vaultFileUri = vaultFile.uri
    }

    fun vaultExists(): Boolean {
        val uri = vaultFileUri ?: return false
        return DocumentFile.fromSingleUri(context, uri)?.exists() == true
    }

    fun readVaultBytes(): ByteArray {
        val uri = vaultFileUri ?: throw IOException("Vault not connected")
        if (!vaultExists()) {
            throw VaultMissingException()
        }
        return context.contentResolver.openInputStream(uri)?.use { stream ->
            stream.readBytes()
        } ?: throw IOException("Cannot read vault file")
    }

    fun unlock(password: String): Vault {
        val data = readVaultBytes()
        return try {
            VaultCrypto.decryptVault(data, password)
        } catch (_: Exception) {
            throw InvalidPasswordException()
        }
    }

    fun disconnect() {
        packageRootUri = null
        vaultFileUri = null
    }

    fun packageLabel(): String {
        val uri = packageRootUri ?: return "Not connected"
        return DocumentFile.fromTreeUri(context, uri)?.name ?: uri.lastPathSegment.orEmpty()
    }
}

class VaultMissingException : IOException("Vault file is missing")
class InvalidPasswordException : IOException("Invalid password")

package io.github.nassct.ierecomp

import androidx.core.content.FileProvider

/** Own authority to avoid merging the update cache with Tauri's generic picker provider. */
class UpdateFileProvider : FileProvider()

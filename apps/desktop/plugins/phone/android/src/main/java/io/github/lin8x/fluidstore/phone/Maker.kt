package io.github.lin8x.fluidstore.phone

import android.content.Context
import android.graphics.Bitmap
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.zip.CRC32
import java.util.zip.ZipInputStream
import javax.security.auth.x500.X500Principal

/**
 * Makes a real Android app for a website, on the phone itself. It starts from the small app in `site/`, fills in
 * the name, address and picture, and signs it with a key that this phone made and never gives away.
 */
internal object Maker {
    /** Every web app's package name starts like this. */
    const val PREFIX = "io.github.lin8x.fluidstore.web."
    private const val KEY = "web-apps"

    fun id(url: String) = PREFIX + "a" + sha(url.toByteArray()).take(12).joinToString("") { "%02x".format(it) }

    fun make(c: Context, url: String, name: String, picture: Bitmap, browser: String): ByteArray {
        val files = LinkedHashMap<String, ByteArray>()
        ZipInputStream(c.assets.open("site.apk")).use { z ->
            while (true) { val e = z.nextEntry ?: break; files[e.name] = z.readBytes() }
        }
        val words = mapOf("fs.fill.in" to id(url), "FS_NAME" to name.take(200), "FS_URL" to url, "FS_BROWSER" to browser)
        files["AndroidManifest.xml"] = fill(files.getValue("AndroidManifest.xml"), words)
        val png = ByteArrayOutputStream().also { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
        files[files.keys.first { it.endsWith("/picture.png") }] = png
        return sign(files)
    }

    private fun sha(vararg b: ByteArray): ByteArray = MessageDigest.getInstance("SHA-256").run { b.forEach { update(it) }; digest() }
    private fun room(n: Int): ByteBuffer = ByteBuffer.allocate(n).order(ByteOrder.LITTLE_ENDIAN)
    private fun int(n: Int): ByteArray = room(4).putInt(n).array()
    /** The parts one after another, with their length in front. */
    private fun part(vararg b: ByteArray): ByteArray = b.fold(int(b.sumOf { it.size })) { a, x -> a + x }

    /** Android's manifest is a tree that points into one list of words. Only that list is written again. */
    fun fill(xml: ByteArray, words: Map<String, String>): ByteArray {
        val b = ByteBuffer.wrap(xml).order(ByteOrder.LITTLE_ENDIAN)
        val at = 8
        check(b.getShort(at).toInt() == 1) { "The manifest has another shape." }
        val head = b.getShort(at + 2).toInt(); val size = b.getInt(at + 4); val n = b.getInt(at + 8)
        val short = b.getInt(at + 16) and 0x100 != 0; val start = at + b.getInt(at + 20)
        check(b.getInt(at + 12) == 0) { "The manifest has another shape." }
        val l = (0 until n).map { i ->
            var p = start + b.getInt(at + head + i * 4)
            if (short) {
                p += if (xml[p].toInt() and 0x80 != 0) 2 else 1
                var len = xml[p].toInt() and 0xff; p++
                if (len and 0x80 != 0) { len = (len and 0x7f shl 8) or (xml[p].toInt() and 0xff); p++ }
                String(xml, p, len, Charsets.UTF_8)
            } else {
                var len = b.getShort(p).toInt() and 0xffff; p += 2
                if (len and 0x8000 != 0) { len = (len and 0x7fff shl 16) or (b.getShort(p).toInt() and 0xffff); p += 2 }
                String(xml, p, len * 2, Charsets.UTF_16LE)
            }
        }
        check(words.keys.all { it in l }) { "The manifest has another shape." }
        val text = ByteArrayOutputStream(); val starts = room(n * 4)
        for (s in l) {
            val w = words[s] ?: s
            starts.putInt(text.size())
            check(w.length < 0x8000) { "This address is too long." }
            text.write(room(2).putShort(w.length.toShort()).array()); text.write(w.toByteArray(Charsets.UTF_16LE)); text.write(ByteArray(2))
        }
        while (text.size() % 4 != 0) text.write(0)
        val now = 28 + n * 4 + text.size()
        val pool = room(28).putShort(1).putShort(28).putInt(now).putInt(n).putInt(0).putInt(0).putInt(28 + n * 4).putInt(0).array() + starts.array() + text.toByteArray()
        val out = xml.copyOfRange(0, at) + pool + xml.copyOfRange(at + size, xml.size)
        ByteBuffer.wrap(out).order(ByteOrder.LITTLE_ENDIAN).putInt(4, out.size)
        return out
    }

    private fun key(): KeyStore.PrivateKeyEntry {
        val s = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        if (!s.containsAlias(KEY)) KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").run {
            initialize(KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_SIGN).setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256).setCertificateSubject(X500Principal("CN=Web apps made on this phone")).build())
            generateKeyPair()
        }
        return s.getEntry(KEY, null) as KeyStore.PrivateKeyEntry
    }

    /** Packs the files without squeezing them, each on a multiple of four, and signs all of it (APK Signature Scheme v2). */
    private fun sign(files: Map<String, ByteArray>): ByteArray {
        val body = ByteArrayOutputStream(); val list = ByteArrayOutputStream()
        for ((name, data) in files) {
            val n = name.toByteArray(); val at = body.size(); val crc = CRC32().apply { update(data) }.value.toInt()
            val pad = (4 - (at + 30 + n.size) % 4) % 4
            // 0x21 is 1 January 1980, the first day this format knows.
            body.write(room(30).putInt(0x04034b50).putShort(10).putShort(0x800).putShort(0).putShort(0).putShort(0x21).putInt(crc).putInt(data.size).putInt(data.size).putShort(n.size.toShort()).putShort(pad.toShort()).array())
            body.write(n); body.write(ByteArray(pad)); body.write(data)
            list.write(room(46).putInt(0x02014b50).putShort(10).putShort(10).putShort(0x800).putShort(0).putShort(0).putShort(0x21).putInt(crc).putInt(data.size).putInt(data.size).putShort(n.size.toShort())
                .putShort(0).putShort(0).putShort(0).putShort(0).putInt(0).putInt(at).array())
            list.write(n)
        }
        val a = body.toByteArray(); val b = list.toByteArray()
        fun end(at: Int) = room(22).putInt(0x06054b50).putShort(0).putShort(0).putShort(files.size.toShort()).putShort(files.size.toShort()).putInt(b.size).putInt(at).putShort(0).array()

        val sums = listOf(a, b, end(a.size)).flatMap { s -> (s.indices step MB).map { i -> s.copyOfRange(i, minOf(i + MB, s.size)) } }.map { sha(byteArrayOf(0xa5.toByte()), int(it.size), it) }
        val sum = sha(byteArrayOf(0x5a), int(sums.size), *sums.toTypedArray())
        val k = key(); val how = int(0x0201) // ECDSA with SHA-256
        val said = part(part(how, part(sum))) + part(part(k.certificate.encoded)) + part()
        val signature = Signature.getInstance("SHA256withECDSA").run { initSign(k.privateKey as PrivateKey); update(said); sign() }
        val signer = part(said) + part(part(how, part(signature))) + part(k.certificate.publicKey.encoded)
        val v2 = part(part(signer))
        val size = 8L + 4 + v2.size + 8 + 16
        val block = room(8).putLong(size).array() + room(12).putLong(4L + v2.size).putInt(0x7109871a).array() + v2 + room(8).putLong(size).array() + "APK Sig Block 42".toByteArray()
        return a + block + b + end(a.size + block.size)
    }

    private const val MB = 1 shl 20
}

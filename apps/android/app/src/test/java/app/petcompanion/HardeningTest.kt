package app.petcompanion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Reads the app's own files, so a careless change fails here first. */
class HardeningTest {
    private val main = File("src/main")
    private val sources = File(main, "java").walkTopDown().filter { it.extension == "kt" }.toList()

    private fun named(tag: String): List<Element> {
        val manifest = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File(main, "AndroidManifest.xml"))
        val found = manifest.getElementsByTagName(tag)
        return (0 until found.length).map { found.item(it) as Element }
    }

    @Test
    fun onlyTheLauncherActivityIsExported() {
        val parts = listOf("activity", "service", "receiver", "provider").flatMap(::named)
        assertTrue(parts.all { it.hasAttribute("android:exported") })
        val exported = parts.filter { it.getAttribute("android:exported") == "true" }
        assertEquals(listOf(".MainActivity"), exported.map { it.getAttribute("android:name") })
    }

    @Test
    fun theAppAsksForNoMoreThanItNeeds() {
        val expected =
            listOf(
                "FOREGROUND_SERVICE",
                "FOREGROUND_SERVICE_SPECIAL_USE",
                "INTERNET",
                "POST_NOTIFICATIONS",
                "RECEIVE_BOOT_COMPLETED",
                "SYSTEM_ALERT_WINDOW",
                "VIBRATE",
            )
        val asked = named("uses-permission").map { it.getAttribute("android:name").substringAfterLast('.') }
        assertEquals(expected, asked.sorted())
    }

    @Test
    fun everyPendingIntentIsImmutable() {
        val made = Regex("PendingIntent\\.get(Activity|Service|Broadcast)")
        val lines = sources.flatMap { it.readLines() }.filter { made.containsMatchIn(it) }
        assertTrue(lines.size >= 4)
        for (line in lines) assertTrue(line, line.contains("PendingIntent.FLAG_IMMUTABLE"))
    }

    /** The app talks to our backend only and never holds an AI provider's key or address. */
    @Test
    fun noAiProviderIsNamedInTheApp() {
        for (file in sources) {
            val text = file.readText().lowercase()
            for (word in listOf("gemini", "googleapis", "api_key", "apikey")) {
                assertFalse("${file.name} names $word", text.contains(word))
            }
        }
    }
}

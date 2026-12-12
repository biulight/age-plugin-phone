package io.github.biulight.phone_identity

import com.fasterxml.jackson.databind.ObjectMapper
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class PresentationLanguageTest {
    @Test
    fun explicitPreferencesOverrideSystemAndUnsupportedScriptsUseEnglish() {
        fun resolved(preference: String, tag: String) =
            PresentationLanguage.resolve(preference, Locale.forLanguageTag(tag)).tag
        assertEquals("zh-CN", resolved("system", "zh-Hans-SG"))
        assertEquals("zh-CN", resolved("system", "zh-CN"))
        assertEquals("en", resolved("system", "zh-Hant-CN"))
        assertEquals("en", resolved("system", "zh-TW"))
        assertEquals("en", resolved("system", "fr-FR"))
        assertEquals("en", resolved("en", "zh-CN"))
        assertEquals("zh-CN", resolved("zh-CN", "en-US"))
    }

    @Test
    fun bridgeArgumentsCarryOnlyAPreference() {
        val args = ObjectMapper().readValue("""{"preference":"zh-CN"}""", PresentationLanguageArgs::class.java)
        assertEquals("zh-CN", args.preference)
    }
}

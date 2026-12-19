package io.github.biulight.phone_identity

import android.hardware.biometrics.BiometricPrompt
import app.tauri.annotation.InvokeArg
import com.fasterxml.jackson.databind.ObjectMapper
import java.lang.reflect.Modifier
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PhoneIdentityPluginTest {
    @Test
    fun onlyMatchingAttemptCanCloseTheWaitingListenerAndRetryCanRebind() {
        val attempt = StreamPairing(true, "first")
        val listener = attempt.own(PhoneWifiListener.start(port = 0))
        val port = listener.localPort
        val waiting = FutureTask {
            runCatching { listener.accept(PhoneStreamSession.Purpose.PAIRING) }.exceptionOrNull()
        }
        Thread(waiting).start()
        assertFalse(attempt.cancelFromUi(null))
        assertFalse(attempt.cancelFromUi("other"))
        assertTrue(listener.listening)
        assertTrue(attempt.cancelFromUi("first"))
        assertTrue(waiting.get(2, TimeUnit.SECONDS) is StreamTransportException)
        assertEquals("user_cancelled", attempt.cancellation)
        assertFalse(attempt.finish())
        val retry = StreamPairing(true, "second")
        val next = retry.own(PhoneWifiListener.start(port = port))
        assertFalse(retry.cancelFromUi("first"))
        assertTrue(next.listening)
        assertTrue(retry.finish())
        assertFalse(retry.cancelFromUi("second"))
        assertFalse(next.listening)
    }

    @Test
    fun lifecycleCancellationPreventsLateResourceInstallationAndUiHandoff() {
        val attempt = StreamPairing(false, "usb")
        assertTrue(attempt.cancel("lifecycle_cancelled"))
        var closed = false
        val error = runCatching { attempt.own(AutoCloseable { closed = true }) }.exceptionOrNull()
        assertTrue(error is StreamTransportException)
        assertTrue(closed)
        assertFalse(attempt.cancelFromUi("usb"))
        assertFalse(attempt.finish())
        assertEquals("lifecycle_cancelled", attempt.cancellation)
    }

    @Test
    fun streamArgumentsRemainDeserializableInMinifiedBuilds() {
        assertTrue(PairingArgs::class.java.isAnnotationPresent(InvokeArg::class.java))
        val args = ObjectMapper().readValue("""{"attemptId":"attempt"}""", PairingArgs::class.java)
        assertEquals("attempt", args.attemptId)
        assertEquals(null, args.theme)
        val themed = ObjectMapper().readValue("""{"theme":"dark"}""", PairingArgs::class.java)
        assertEquals("dark", themed.theme)
        assertEquals(null, themed.attemptId)
    }

    @Test
    fun revokePairingArgumentsRemainDeserializableInMinifiedBuilds() {
        val argumentClass = RevokePairingArgs::class.java
        assertTrue(Modifier.isPublic(argumentClass.modifiers))
        assertTrue(argumentClass.isAnnotationPresent(InvokeArg::class.java))

        val arguments = ObjectMapper().readValue(
            """{"handle":"synthetic-handle"}""",
            argumentClass,
        )
        assertEquals("synthetic-handle", arguments.handle)
    }

    @Test
    fun cancellationAndTimeoutRemainDistinctFailures() {
        assertEquals(
            "user_cancelled",
            PhoneIdentityPlugin.authenticationErrorCategory(
                BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
            ),
        )
        assertEquals(
            "user_cancelled",
            PhoneIdentityPlugin.authenticationErrorCategory(
                BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
            ),
        )
        assertEquals(
            "authentication_timeout",
            PhoneIdentityPlugin.authenticationErrorCategory(BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT),
        )
        assertEquals(
            "authentication_failed",
            PhoneIdentityPlugin.authenticationErrorCategory(BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT),
        )
    }

    @Test
    fun unrecognizedBiometricKeepsTheCurrentPromptPending() {
        assertEquals(
            AuthenticationFailureDisposition.KEEP_PENDING,
            PhoneIdentityPlugin.authenticationFailureDisposition(),
        )
    }

    @Test
    fun rejectsWrongCurveAndNonEcPeerKeys() {
        val p384 = KeyPairGenerator.getInstance("EC").apply {
            initialize(ECGenParameterSpec("secp384r1"))
        }.generateKeyPair()
        val rsa = KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()

        assertFalse(PhoneIdentityPlugin.isP256PublicKey(p384.public))
        assertFalse(PhoneIdentityPlugin.isP256PublicKey(rsa.public))
    }
}

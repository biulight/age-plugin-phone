# age-plugin-phone-core

P-256 recipients and the frozen phone protocol v2, suite 1. Version 0.1.0 keeps
the default paired `phone` format and both `p256tag` and `p256tagv2`.

Always include a verified independent recovery recipient when encrypting;
this project is provided as-is without a third-party security audit.
Desktop hardware key support requires
Windows with TPM 2.0 or macOS with Secure Enclave (Apple Silicon or Intel with T2).
Other desktop targets remain software prototypes.

See https://github.com/biulight/age-plugin-phone for architecture and installation.

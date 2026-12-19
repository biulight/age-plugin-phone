import Foundation

struct PresentationLanguageArgs: Decodable {
    let preference: String?
}

enum PresentationLanguage: String {
    case english = "en"
    case simplifiedChinese = "zh-CN"

    static func preference(update: String? = nil) throws -> String {
        let directory = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: update != nil
        )
        let url = directory.appendingPathComponent("phone-presentation-language")
        if let update {
            guard update == "system" || Self(rawValue: update) != nil else {
                throw CocoaError(.fileWriteUnknown)
            }
            try Data(update.utf8).write(to: url, options: .atomic)
            return update
        }
        guard let value = try? String(contentsOf: url, encoding: .utf8),
              Self(rawValue: value) != nil else { return "system" }
        return value
    }

    static func resolve(_ preference: String, system: String) -> Self {
        if let selected = Self(rawValue: preference) { return selected }
        let locale = Locale(identifier: system)
        if #available(iOS 16, macOS 13, *) {
            guard locale.language.languageCode?.identifier == "zh" else { return .english }
            return locale.language.script?.identifier == "Hans" ? .simplifiedChinese : .english
        } else {
            guard locale.languageCode == "zh" else { return .english }
            if let script = locale.scriptCode { return script == "Hans" ? .simplifiedChinese : .english }
            return ["HK", "MO", "TW"].contains(locale.regionCode ?? "") ? .english : .simplifiedChinese
        }
    }

    static var current: Self {
        resolve((try? preference()) ?? "system", system: Locale.preferredLanguages.first ?? "en")
    }

    func text(_ en: String, _ zh: String) -> String {
        self == .simplifiedChinese ? zh : en
    }

    func deletionPrompt(_ status: IdentityStatusReport) -> (title: String, message: String, action: String)? {
        if status.state == "deletion_pending" {
            return (
                text("Finish identity deletion?", "完成身份删除？"),
                text("Deletion has already started. Finish removing remaining keys and pairings. Encrypted files will remain.",
                     "删除已开始。继续清理剩余密钥和配对，密文仍会保留。"),
                text("Finish cleanup", "完成清理")
            )
        }
        guard status.state == "ready", let recipient = status.publicRecipient,
              !recipient.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
        let count = status.pairedDesktops.count
        return (
            text("Delete phone identity?", "删除手机身份？"),
            text("Public recipient", "公开收件人") + "\n\(recipient)\n\n" +
                text("Pairings affected: \(count)", "受影响的配对数：\(count)") + "\n\n" +
                text("This permanently deletes the Secure Enclave identity and revokes all pairings. Encrypted files remain. Confirm only if you have verified independent recovery.",
                     "这将永久删除 Secure Enclave 身份并撤销全部配对。密文仍会保留。仅在已验证独立恢复方式可用后确认。"),
            text("I verified recovery. Delete", "已验证恢复，删除身份")
        )
    }
}

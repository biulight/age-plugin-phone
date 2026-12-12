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
}

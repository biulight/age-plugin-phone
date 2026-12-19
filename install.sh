#!/bin/sh
# macOS 14+ on Apple Silicon. Inspect this script before running it.
# The ad-hoc signature and checksums do not authenticate a replaced Release.
set -eu
umask 077
original_path=${PATH-}
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH LC_ALL=C
unset CDPATH TAR_OPTIONS
release_version='__AGE_PLUGIN_PHONE_VERSION__'
repo=biulight/age-plugin-phone
cli=age-plugin-phone

fail() { printf 'Installation stopped: %s\n' "$1" >&2; exit 1; }

download() {
    curl -q -fsSL --proto '=https' --proto-redir '=https' --max-redirs 6 \
        --connect-timeout 15 --max-time 120 --max-filesize "$3" -o "$2" "$1" ||
        fail "Could not download $2."
}

resolve_version() {
    version=${AGE_PLUGIN_PHONE_VERSION:-$release_version}
    if [ "$version" = latest ]; then
        download "https://api.github.com/repos/$repo/releases/latest" latest.json 1048576
        for key in draft prerelease; do
            [ "$(plutil -extract "$key" raw -expect bool -o - latest.json)" = false ] ||
                fail 'Expected a published stable release.'
        done
        version=$(plutil -extract tag_name raw -expect string -o - latest.json)
        [ "$version" = v0.1.0 ] || fail 'No supported stable release.'
    fi
    version=${version#v}
    case "$version" in ''|*[!0-9a-z.-]*) fail 'Invalid version.' ;; esac
    printf '%s\n' "$version" | grep -Eq '^0\.1\.0(-beta\.([89]|[1-9][0-9]+)|-rc\.[1-9][0-9]*)?$' ||
        fail 'Choose 0.1.0-beta.8 or later in the 0.1.0 series, an RC or 0.1.0.'
}

check_path() {
    case "$1" in
        /*) ;;
        *) fail 'Use an absolute local path.' ;;
    esac
    case "$1/" in *//*|*/./*|*/../*|*:*|*[[:cntrl:]]*) fail 'Unsafe path.' ;; esac
}

# Inspect existing parents before creating anything. Compare existing directories
# by identity too, including case and normalization aliases on APFS.
check_directory() {
    check_path "$1"
    remaining=${1#/}
    parent=
    while [ -n "$remaining" ]; do
        parent="$parent/${remaining%%/*}"
        case "$remaining" in */*) remaining=${remaining#*/} ;; *) remaining= ;; esac
        [ ! -L "$parent" ] || fail 'Choose a path without symbolic links.'
        [ -e "$parent" ] || continue
        [ -d "$parent" ] && [ -x "$parent" ] || fail 'Directory is inaccessible.'
        [ "$2" = install ] || continue
        owner=$(stat -f %u "$parent")
        mode=$(stat -f %Op "$parent")
        [ "$owner" = "$uid" ] || [ "$owner" = 0 ] || fail 'Untrusted directory owner.'
        if [ "$((0$mode & 022))" -ne 0 ]; then
            [ "$owner" = 0 ] && [ "$((0$mode & 01000))" -ne 0 ] || fail 'Shared writable directory.'
        fi
        check_acl "$parent"
    done
}

check_acl() {
    acl=$(ls -lde "$1") || fail 'Cannot inspect permissions.'
    if printf '%s\n' "$acl" | grep -Eq '^[[:space:]]*[0-9]+:.* allow '; then
        fail 'Choose a location without additional access grants.'
    fi
}

# Resolve relative Cargo roots once, before changing directories. Keep ".."
# for filesystem lookup since its preceding component may be a symlink.
cargo_bin_path() {
    /usr/bin/perl -T -MCwd=getcwd -MFile::Spec -e '
        my $path = "$ARGV[0]/bin";
        if ($path !~ m{^/}) {
            my $cwd = getcwd() // die "Cannot resolve the Cargo launch directory.\n";
            $path = "$cwd/$path";
        }
        print File::Spec->canonpath($path);
    ' -- "$1"
}

# Existing ancestors can have multiple spellings. Anchor comparisons to
# device/inode and fold the remaining components before creating anything.
# Use the system Perl runtime (also used by shasum), without user modules.
check_separation() {
    /usr/bin/perl -T -Mstrict -Mwarnings -MEncode -MUnicode::Normalize=NFD -e '
        use feature "fc";
        sub folded {
            return NFD(fc(NFD(decode("UTF-8", $_[0], Encode::FB_CROAK | Encode::LEAVE_SRC))));
        }
        sub ancestors {
            my ($path) = @_;
            my ($suffix, %parts) = ("");
            while (1) {
                my @st = stat($path);
                # If ".." revisits an ancestor, retain the shortest suffix.
                $parts{"$st[0]:$st[1]"} //= folded($suffix) if @st;
                last if $path eq "/";
                $path =~ s{/([^/]*)\z}{} or die "Expected an absolute path\n";
                $suffix = "/$1$suffix";
                $path ||= "/";
            }
            return \%parts;
        }
        my ($dir, $cli, $stage, @protected) = @ARGV;
        my $base = ancestors($dir);
        for my $root (@protected) {
            my $other = ancestors($root);
            for my $id (keys %$other) {
                next unless exists $base->{$id};
                my $dest = "$base->{$id}/";
                my $excluded = "$other->{$id}/";
                exit 1 if index($dest, $excluded) == 0 ||
                          index($excluded, "$dest$cli/") == 0 ||
                          index($excluded, "$dest$stage/") == 0;
            }
        }
    ' "$dir" "$cli" "$stage" "$default_config" "$config" "$cargo_bin" "$cargo_install_bin" "$HOME/.cargo/bin" ||
        fail 'Keep installation separate from configuration and Cargo. Choose another directory.'
}

check_target() {
    check_separation
    # Cargo --root is not necessarily present in a later shell environment.
    # Treat even unreadable or linked records as a managed installation root.
    if [ . -ef ../bin ]; then
        for record in ../.crates.toml ../.crates2.json; do
            if [ -e "$record" ] || [ -L "$record" ]; then
                fail 'Cargo manages this bin directory. Choose another AGE_PLUGIN_PHONE_INSTALL_DIR.'
            fi
        done
    fi
    [ ! -L "$cli" ] || fail 'Refusing to replace a link.'
    if [ -e "$cli" ]; then
        [ -f "$cli" ] && [ -x "$cli" ] && [ "$(stat -f '%u:%l' "$cli")" = "$uid:1" ] ||
            fail 'Expected a user-owned regular executable.'
        mode=$(stat -f %Op "$cli")
        [ "$((0$mode & 07022))" -eq 0 ] || fail 'Unsafe executable permissions. Choose another directory.'
        check_acl "$cli"
    fi
}

sha() {
    line=$(shasum -a 256 < "$1") || fail 'Cannot read file.'
    printf '%s\n' "${line%% *}"
}

verify() {
    actual=$(sha "$1")
    expected=$(awk -v name="$2" '
        length($1) != 64 || $1 !~ /^[a-f0-9]+$/ || $2 !~ /^[A-Za-z0-9][A-Za-z0-9._-]*$/ ||
        $0 != $1 "  " $2 || seen[tolower($2)]++ { exit 1 }
        $2 == name { hash=$1 }
        END { if (length(hash) != 64) exit 1; print hash }
    ' SHA256SUMS.txt) || fail 'Malformed, duplicate or missing checksum.'
    [ "$actual" = "$expected" ] || fail "SHA-256 mismatch for $2."
}

prepare() {
    resolve_version
    archive="$cli-$version-darwin-arm64.tar.gz"
    base="https://github.com/$repo/releases/download/v$version"
    printf 'Downloading %s %s for macOS ARM64 (ad-hoc, not notarized).\n' "$cli" "$version"
    download "$base/SHA256SUMS.txt" SHA256SUMS.txt 65536
    download "$base/$archive" archive.gz 134217728
    verify archive.gz "$archive"
    # Bound decompression, including listing. Never extract archive paths.
    (ulimit -f 131072 && gzip -dc archive.gz > archive.tar) || fail 'Invalid or oversized archive.'
    names=$(tar -tf archive.tar) || fail 'Cannot list archive.'
    [ "$names" = "$(printf '%s\n' "$cli" LICENSE "v$version.md" macos-quickstart.md)" ] ||
        fail 'Unexpected archive layout.'
    tar -tvf archive.tar > listing || fail 'Cannot inspect archive.'
    awk '!/^-/ {exit 1} END {if (NR != 4) exit 1}' listing || fail 'Expected regular files only.'
    (ulimit -f 131072 && tar -xOf archive.tar age-plugin-phone > "$cli") || fail 'Cannot extract plugin.'
    verify "$cli" "$cli"
    chmod 755 "$cli"
    codesign --verify --strict "./$cli" || fail 'Invalid code signature.'
    codesign -dv "./$cli" 2>signature || fail 'Cannot inspect signature.'
    grep -qx 'Signature=adhoc' signature || fail 'Unexpected signature type.'
    actual_version=$("./$cli" --version) || fail 'Cannot run the downloaded plugin. Keep Gatekeeper enabled.'
    [ "$actual_version" = "$cli $version" ] || fail 'Executable version mismatch.'
}

report() {
    printf 'Installed %s %s at %s/%s\n' "$cli" "$version" "$dir" "$cli"
    rest=$original_path:
    first=
    while [ -n "$rest" ]; do
        entry=${rest%%:*}
        rest=${rest#*:}
        case "$entry" in /*) ;; *) printf 'Check relative or empty PATH entries.\n'; continue ;; esac
        copy=$entry/$cli
        if [ -f "$copy" ] && [ -x "$copy" ]; then
            if [ -z "$first" ]; then first=$copy; printf 'First on PATH: %s\n' "$copy"; fi
            if [ ! "$copy" -ef "$cli" ]; then printf 'Another copy on PATH: %s\n' "$copy"; fi
        fi
    done
    if [ -z "$first" ] || [ ! "$first" -ef "$cli" ]; then
        printf 'Put the installation directory first in PATH. For this shell:\n'
        quoted=$(printf '%s' "$dir" | sed "s/'/'\\\\''/g")
        printf "  export PATH='%s'\"\${PATH:+:\$PATH}\"\n" "$quoted"
    fi
    printf 'PATH unchanged. Reopen your shell and Shine. Check with type -a age-plugin-phone.\n'
}

cleanup() {
    # Never recursively delete an unexpected file or follow a replaced directory.
    [ ! -L "$dir/$stage" ] && [ "$(stat -f '%d:%i' "$dir/$stage")" = "$stage_id" ] || return 1
    (
        cd "$dir/$stage" || exit 1
        rm -f latest.json SHA256SUMS.txt archive.gz archive.tar listing signature "$cli"
    ) && rmdir "$dir/$stage"
}

main() {
    [ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] ||
        fail 'Use a native Apple Silicon shell on macOS.'
    os=$(sw_vers -productVersion)
    [ "${os%%.*}" -ge 14 ] || fail 'macOS 14 or later required.'
    uid=$(id -u)
    [ "$uid" != 0 ] || fail 'Run as a standard user without sudo.'
    check_path "$HOME"
    dir=${AGE_PLUGIN_PHONE_INSTALL_DIR:-$HOME/.local/bin}
    default_config=$HOME/Library/Application\ Support/age-plugin-phone
    config=${AGE_PLUGIN_PHONE_CONFIG_DIR-$default_config}
    cargo_bin=$(cargo_bin_path "${CARGO_HOME:-$HOME/.cargo}")
    cargo_install_bin=$cargo_bin
    if [ -n "${CARGO_INSTALL_ROOT:-}" ]; then
        cargo_install_bin=$(cargo_bin_path "$CARGO_INSTALL_ROOT")
    fi
    check_directory "$default_config" config
    check_directory "$config" config
    stage=.age-plugin-phone.install
    check_directory "$dir" install
    check_separation
    mkdir -p "$dir"
    check_directory "$dir" install
    cd -P "$dir"
    [ "$(stat -f %u .)" = "$uid" ] || fail 'Use a user-owned installation directory.'
    check_target
    # Hold a private subdirectory as an exclusive lock on this filesystem.
    mkdir "$stage" || fail 'Another install may be active. Inspect the installation directory.'
    stage_id=$(stat -f '%d:%i' "$stage")
    trap 'cleanup || printf "Check staging directory in %s\n" "$dir" >&2' EXIT
    trap 'exit 1' HUP INT TERM
    cd "$stage"
    prepare
    cd ..
    [ . -ef "$dir" ] && [ "$(stat -f '%d:%i' "$stage")" = "$stage_id" ] || fail 'Directory changed.'
    check_target
    if [ ! -f "$cli" ] || ! cmp -s "$stage/$cli" "$cli"; then
        # A same-volume rename keeps the working file in place until commit.
        mv -f "$stage/$cli" "./$cli" || fail 'Replacement failed. Check the previous installation.'
    fi
    report || :
}

main "$@"

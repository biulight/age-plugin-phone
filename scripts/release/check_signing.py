"""Check the dispatched checkout before signing and again before promotion."""
import os
import subprocess
import sys

sys.dont_write_bytecode = True

from candidate import CHECKOUT_STATUS, require
from gates import GitHub, Stop, dispatch_gate


def require_clean_checkout():
    # Keep paths out of the log even if Git itself fails.
    try:
        changes = subprocess.check_output(CHECKOUT_STATUS, stderr=subprocess.DEVNULL)
    except (OSError, subprocess.CalledProcessError):
        raise Stop('checkout-status-unavailable') from None
    require(not changes, 'dirty-checkout')


def verify(api):
    require_clean_checkout()
    sha = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    version = subprocess.check_output(['scripts/check-release-version.sh'], text=True).strip()
    ci = dispatch_gate(api, os.environ['EXPECTED_COMMIT'], sha, version,
                       os.environ.get('RELEASE_VERSION', version))
    return version, sha, ci


def main():
    version, sha, ci = verify(GitHub())
    print(f"Verified full main {ci['event']} CI {ci['run_id']} attempt {ci['attempt']} for {sha}")


if __name__ == '__main__':
    try:
        main()
    except Stop as error:
        raise SystemExit(str(error)) from None

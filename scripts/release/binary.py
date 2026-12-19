"""CLI for the binary release workflow. Emit only fixed failure codes."""
import os
from pathlib import Path
import sys

sys.dont_write_bytecode = True  # Local imports must not dirty a clean release checkout.

from build_release import assemble, check_key, context, metadata, platform_job, recheck
from candidate import Stop, require
from check_signing import require_clean_checkout
from publish_release import ReleaseAPI, publish


def main():
    operation = sys.argv[1]
    acceptance = os.environ['ACCEPTANCE_ONLY']
    require(acceptance in ('true', 'false'), 'invalid-acceptance-mode')
    acceptance = acceptance == 'true'
    api = ReleaseAPI()
    if operation == 'metadata':
        metadata(api, acceptance)
    elif operation in ('before-windows', 'before-macos') and not acceptance:
        require_clean_checkout()
        context()
    elif operation == 'before-sign':
        recheck(api, context(), acceptance=acceptance)
    elif operation == 'check-key':
        require_clean_checkout()
        context()
        check_key()
    elif operation in ('windows', 'macos', 'android'):
        require_clean_checkout()
        platform_job(operation, context(), Path(os.environ['RUNNER_TEMP']) / 'platform', acceptance)
    elif operation == 'assemble' and not acceptance:
        assemble(api, context(), Path(os.environ['RUNNER_TEMP']) / 'candidate')
    elif operation == 'publish' and not acceptance:
        publish(api, context(publishing=True))
    else:
        raise Stop('unsupported-release-operation')


if __name__ == '__main__':
    try:
        main()
    except Stop as error:
        raise SystemExit(str(error)) from None
    except Exception as error:
        raise SystemExit('release-operation-failed-' + type(error).__name__) from None

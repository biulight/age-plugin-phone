"""CLI for the binary release workflow. Emit only fixed failure codes."""
import os
from pathlib import Path
import sys

from build_release import assemble, check_key, context, metadata, platform_job, recheck
from candidate import Stop, require
from publish_release import ReleaseAPI, publish


def main():
    operation = sys.argv[1]
    acceptance = os.environ['ACCEPTANCE_ONLY']
    require(acceptance in ('true', 'false'), 'invalid-acceptance-mode')
    acceptance = acceptance == 'true'
    api = ReleaseAPI()
    if operation == 'metadata':
        metadata(api, acceptance)
    elif operation == 'before-sign':
        recheck(api, context(), acceptance=acceptance)
    elif operation == 'check-key':
        context()
        check_key()
    elif operation in ('windows', 'android'):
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

# config/settings.py

import os
import sys


def get_required_env(var_name: str, description: str) -> str:
    """Get a required environment variable or exit with a helpful error message."""
    value = os.getenv(var_name)
    if not value or value in ['your_organization', 'your_personal_access_token']:
        print(f"Error: {var_name} environment variable is not set.", file=sys.stderr)
        print(f"  {description}", file=sys.stderr)
        print(f"\nPlease set it using:", file=sys.stderr)
        print(f"  export {var_name}=<value>", file=sys.stderr)
        print(f"\nOr create a .env file with:", file=sys.stderr)
        print(f"  {var_name}=<value>", file=sys.stderr)
        sys.exit(1)
    return value


AZDO_ORGANIZATION = get_required_env(
    'AZDO_ORGANIZATION',
    'Your Azure DevOps organization name (e.g., mycompany)'
)
AZDO_PAT = get_required_env(
    'AZDO_PAT',
    'Your Azure DevOps Personal Access Token with read/execute pipeline permissions'
)


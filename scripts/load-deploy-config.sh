#!/usr/bin/env bash
# Load or prompt for local deploy paths. Source from other scripts:
#   source "$(dirname "${BASH_SOURCE[0]}")/load-deploy-config.sh"
#   deploy_config_init "$ROOT" require_usb
set -euo pipefail

deploy_fs_type() {
    df -T "$1" 2>/dev/null | awk 'NR==2 {print $2}'
}

deploy_is_unsuitable_build_fs() {
    local fstype
    fstype="$(deploy_fs_type "$1")"
    case "${fstype,,}" in
        exfat | vfat | fat | fat32 | ntfs | fuseblk | msdos) return 0 ;;
        *) return 1 ;;
    esac
}

deploy_suggest_build_dir() {
    local repo_root="$1"
    local name
    name="$(basename "$repo_root")"
    echo "$HOME/code/$name"
}

deploy_config_init() {
    local repo_root="$1"
    local require_usb="${2:-0}"
    local had_config=0
    local repo_fs suggested_build

    DEPLOY_REPO_ROOT="$repo_root"
    DEPLOY_CONFIG_FILE="$repo_root/scripts/deploy.config"

    USB_APP="${USB_APP:-}"
    BUILD_DIR="${BUILD_DIR:-}"

    if [[ -f "$DEPLOY_CONFIG_FILE" ]]; then
        had_config=1
        # shellcheck disable=SC1090
        source "$DEPLOY_CONFIG_FILE"
    fi

    # Environment variables override the config file.
    USB_APP="${USB_APP:-${DEPLOY_USB_APP:-}}"
    BUILD_DIR="${BUILD_DIR:-${DEPLOY_BUILD_DIR:-}}"

    repo_fs="$(deploy_fs_type "$repo_root")"
    suggested_build="$(deploy_suggest_build_dir "$repo_root")"

    if [[ -z "$BUILD_DIR" ]]; then
        echo ""
        if deploy_is_unsuitable_build_fs "$repo_root"; then
            echo "WARNING: repo is on $repo_fs — Rust builds fail on exFAT/USB (Text file busy)."
            echo "Use a native Linux path for BUILD_DIR, e.g. $suggested_build"
            read -rp "BUILD_DIR [$suggested_build]: " BUILD_DIR
            BUILD_DIR="${BUILD_DIR:-$suggested_build}"
        else
            echo "Build directory (where cargo runs)."
            echo "Press Enter to build inside the repo: $repo_root"
            read -rp "BUILD_DIR: " BUILD_DIR
            BUILD_DIR="${BUILD_DIR:-$repo_root}"
        fi
    fi

    if deploy_is_unsuitable_build_fs "$BUILD_DIR"; then
        echo "error: BUILD_DIR ($BUILD_DIR) is on $(deploy_fs_type "$BUILD_DIR")" >&2
        echo "Cargo cannot build on exFAT/FAT/NTFS. Set BUILD_DIR to ext4, e.g.:" >&2
        echo "  BUILD_DIR=$suggested_build" >&2
        exit 1
    fi

    if [[ "$require_usb" == "1" && -z "$USB_APP" ]]; then
        echo ""
        echo "USB app folder — where usb-otp and vault/ live on your drive."
        while [[ -z "$USB_APP" ]]; do
            read -rp "USB_APP: " USB_APP
            if [[ -z "$USB_APP" ]]; then
                echo "Path is required." >&2
            fi
        done
    fi

    if [[ -n "$USB_APP" && ! -d "$USB_APP" ]]; then
        read -rp "Directory not found: $USB_APP — create it? [y/N] " create_usb
        if [[ "${create_usb,,}" == "y" ]]; then
            mkdir -p "$USB_APP"
        else
            echo "error: USB app directory not found: $USB_APP" >&2
            exit 1
        fi
    fi

    if [[ ! -d "$BUILD_DIR" ]]; then
        mkdir -p "$BUILD_DIR"
    fi

    if [[ "$had_config" -eq 0 ]]; then
        read -rp "Save paths to scripts/deploy.config for next time? [Y/n] " save_cfg
        if [[ -z "$save_cfg" || "${save_cfg,,}" == "y" ]]; then
            deploy_config_save
        fi
    fi
}

deploy_config_save() {
    cat > "$DEPLOY_CONFIG_FILE" <<EOF
# Local deploy settings (gitignored). See deploy.config.example.
USB_APP="$USB_APP"
BUILD_DIR="$BUILD_DIR"
EOF
    echo "Saved $DEPLOY_CONFIG_FILE"
}

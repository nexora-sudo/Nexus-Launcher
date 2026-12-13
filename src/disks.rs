use crate::models::DiskInfo;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use sysinfo::{DiskKind, Disks};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
};

const DRIVE_REMOVABLE_TYPE: u32 = 2;
const DRIVE_FIXED_TYPE: u32 = 3;

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn detect_ssd_via_ioctl(letter: char) -> Option<bool> {
    let device_path = format!(r"\\.\{}:", letter);
    let wide = to_wide_null(&device_path);

    unsafe {
        let handle = CreateFileW(
            wide.as_ptr(),
            0, // Zero access allows querying storage properties without admin elevation
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );

        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return None;
        }

        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };

        let mut descriptor: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut bytes_returned: u32 = 0;

        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            &query as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            &mut descriptor as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
        );

        CloseHandle(handle);

        if ok != 0 && bytes_returned >= std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32
        {
            // IncursSeekPenalty == 0 means no mechanical seek penalty -> SSD
            Some(descriptor.IncursSeekPenalty == 0)
        } else {
            None
        }
    }
}

fn read_volume_label(root: &str) -> String {
    let wide_root = to_wide_null(root);
    let mut name_buf = [0u16; 261];
    unsafe {
        let ok = GetVolumeInformationW(
            wide_root.as_ptr(),
            name_buf.as_mut_ptr(),
            name_buf.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        );
        if ok != 0 {
            let len = name_buf.iter().position(|&c| c == 0).unwrap_or(0);
            let label = String::from_utf16_lossy(&name_buf[..len]).trim().to_string();
            return label;
        }
    }
    String::new()
}

pub fn get_system_disks() -> Vec<DiskInfo> {
    // Build sysinfo map as fallback for disk kind classification
    let sys_disks = Disks::new_with_refreshed_list();
    let mut sysinfo_kind_map: HashMap<char, DiskKind> = HashMap::new();
    for d in sys_disks.list() {
        if let Some(mount) = d.mount_point().to_str() {
            if let Some(ch) = mount.chars().next() {
                sysinfo_kind_map.insert(ch.to_ascii_uppercase(), d.kind());
            }
        }
    }

    let bitmask = unsafe { GetLogicalDrives() };
    let mut result = Vec::new();

    for i in 0..26u32 {
        if (bitmask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{}:\\", letter);
        let wide_root = to_wide_null(&root);

        let drive_type = unsafe { GetDriveTypeW(wide_root.as_ptr()) };
        if drive_type != DRIVE_FIXED_TYPE && drive_type != DRIVE_REMOVABLE_TYPE {
            continue;
        }

        let mut free_available: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;

        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide_root.as_ptr(),
                &mut free_available,
                &mut total_bytes,
                &mut total_free,
            )
        };

        if ok == 0 || total_bytes == 0 {
            continue;
        }

        // Skip tiny flash drives/card readers under 4 GB if removable
        if drive_type == DRIVE_REMOVABLE_TYPE && total_bytes < 4 * 1024 * 1024 * 1024 {
            continue;
        }

        let used_bytes = total_bytes.saturating_sub(total_free);
        let used_percent = if total_bytes > 0 {
            ((used_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        let disk_type = if drive_type == DRIVE_REMOVABLE_TYPE {
            "USB".to_string()
        } else if let Some(is_ssd) = detect_ssd_via_ioctl(letter) {
            if is_ssd {
                "SSD".to_string()
            } else {
                "HD".to_string()
            }
        } else {
            match sysinfo_kind_map.get(&letter) {
                Some(DiskKind::SSD) => "SSD".to_string(),
                Some(DiskKind::HDD) => "HD".to_string(),
                _ => "SSD".to_string(),
            }
        };

        let mut label = read_volume_label(&root);
        if label.is_empty() {
            label = if letter == 'C' {
                "Sistema".to_string()
            } else {
                format!("Disco {}", letter)
            };
        }

        result.push(DiskInfo {
            letter: format!("{}:", letter),
            mount_point: root,
            label,
            disk_type,
            total_bytes,
            free_bytes: total_free,
            used_bytes,
            used_percent,
        });
    }

    result
}

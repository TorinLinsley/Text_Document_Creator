use crate::ffi::*;
use crate::sys::*;

const CLSID_AUTOMATION: GUID = GUID { d1: 0xFF48_DBA4, d2: 0x60EF, d3: 0x4201, d4: [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E] };
const IID_AUTOMATION: GUID = GUID { d1: 0x30CB_E57D, d2: 0xD9D0, d3: 0x452A, d4: [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE] };
const IID_INVOKE_UIA: GUID = GUID { d1: 0xFB37_7FBE, d2: 0x8EA6, d3: 0x46D5, d4: [0x9C, 0x73, 0x64, 0x99, 0x64, 0x2D, 0x30, 0x59] };
const IID_VALUE_UIA: GUID = GUID { d1: 0xA94C_D8B1, d2: 0x0844, d3: 0x4CD6, d4: [0x9D, 0x2D, 0x64, 0x05, 0x37, 0xAB, 0x39, 0xE9] };

const CLSCTX_INPROC_SERVER_UIA: u32 = 1;
const COINIT_APARTMENT_UIA: u32 = 2;
const CONTROL_EDIT_UIA: i32 = 50004;
const CONTROL_BUTTON_UIA: i32 = 50000;
const CONTROL_HYPERLINK_UIA: i32 = 50005;
const PATTERN_INVOKE_UIA: i32 = 10000;
const PATTERN_VALUE_UIA: i32 = 10002;
const MAX_CHILDREN_UIA: usize = 48;
const MAX_DEPTH_UIA: u32 = 6;
const VK_ESCAPE_UIA: u32 = 0x1B;
const HIDDEN_LEVEL_TEXT: &str = "隐藏的层级";

type ElementFromHandleFn = unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> HRESULT;
type WalkerFn = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
type ChildFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
type SiblingFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
type ControlTypeFn = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
type NameFn = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT;
type PatternAsFn = unsafe extern "system" fn(*mut c_void, i32, *const GUID, *mut *mut c_void) -> HRESULT;
type InvokeFn = unsafe extern "system" fn(*mut c_void) -> HRESULT;

unsafe fn release(object: *mut c_void) {
    if !object.is_null() {
        let call: ReleaseFn = core::mem::transmute(vtable_entry(object, 2));
        call(object);
    }
}

unsafe fn take_bstr(text: *mut u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *text.add(len) != 0 && len < 512 {
        len += 1;
    }
    let value = String::from_utf16_lossy(core::slice::from_raw_parts(text, len));
    SysFreeString(text);
    value
}

unsafe fn control_type(object: *mut c_void) -> i32 {
    let call: ControlTypeFn = core::mem::transmute(vtable_entry(object, 21));
    let mut value = 0i32;
    if call(object, &mut value) != 0 {
        return 0;
    }
    value
}

unsafe fn element_name(object: *mut c_void) -> String {
    let call: NameFn = core::mem::transmute(vtable_entry(object, 23));
    let mut text: *mut u16 = core::ptr::null_mut();
    if call(object, &mut text) != 0 {
        return String::new();
    }
    take_bstr(text)
}

unsafe fn pattern_of(object: *mut c_void, pattern: i32, iid: &GUID) -> *mut c_void {
    let call: PatternAsFn = core::mem::transmute(vtable_entry(object, 14));
    let mut value: *mut c_void = core::ptr::null_mut();
    if call(object, pattern, iid, &mut value) != 0 || value.is_null() {
        return core::ptr::null_mut();
    }
    value
}

unsafe fn invoke(object: *mut c_void) {
    let pattern = pattern_of(object, PATTERN_INVOKE_UIA, &IID_INVOKE_UIA);
    if pattern.is_null() {
        return;
    }
    let call: InvokeFn = core::mem::transmute(vtable_entry(pattern, 3));
    call(pattern);
    release(pattern);
}

unsafe fn value_text(object: *mut c_void) -> String {
    let pattern = pattern_of(object, PATTERN_VALUE_UIA, &IID_VALUE_UIA);
    if pattern.is_null() {
        return String::new();
    }
    let call: NameFn = core::mem::transmute(vtable_entry(pattern, 4));
    let mut text: *mut u16 = core::ptr::null_mut();
    let value = if call(pattern, &mut text) != 0 { String::new() } else { take_bstr(text) };
    release(pattern);
    value
}

unsafe fn children_of(walker: *mut c_void, parent: *mut c_void) -> Vec<*mut c_void> {
    let first: ChildFn = core::mem::transmute(vtable_entry(walker, 4));
    let next: SiblingFn = core::mem::transmute(vtable_entry(walker, 6));
    let mut list: Vec<*mut c_void> = Vec::new();
    let mut child: *mut c_void = core::ptr::null_mut();
    if first(walker, parent, &mut child) != 0 || child.is_null() {
        return list;
    }
    list.push(child);
    while list.len() < MAX_CHILDREN_UIA {
        let mut sibling: *mut c_void = core::ptr::null_mut();
        if next(walker, *list.last().unwrap(), &mut sibling) != 0 || sibling.is_null() {
            break;
        }
        list.push(sibling);
    }
    list
}

unsafe fn release_all(list: &[*mut c_void]) {
    for item in list.iter() {
        release(*item);
    }
}

unsafe fn breadcrumb_text(list: &[*mut c_void]) -> Option<String> {
    if list.len() < 4 || control_type(list[0]) != CONTROL_BUTTON_UIA {
        return None;
    }
    let mut segments: Vec<String> = Vec::new();
    for item in list.iter().skip(1) {
        let kind = control_type(*item);
        if kind == CONTROL_HYPERLINK_UIA {
            let text = element_name(*item);
            if text.is_empty() {
                return None;
            }
            segments.push(text);
        } else if kind != CONTROL_BUTTON_UIA {
            return None;
        }
    }
    let drive = segments[0].as_bytes();
    if drive.len() != 2 || drive[1] != b':' {
        return None;
    }
    let mut path = segments.join("\\");
    if path.as_bytes()[1] == b':' && path.len() == 2 {
        path.push('\\');
    }
    if std::path::Path::new(&path).is_dir() {
        Some(path)
    } else {
        None
    }
}

unsafe fn address_list(walker: *mut c_void, node: *mut c_void, depth: u32) -> Option<Vec<*mut c_void>> {
    if depth > MAX_DEPTH_UIA {
        return None;
    }
    let list = children_of(walker, node);
    if list.len() >= 4 && control_type(list[0]) == CONTROL_BUTTON_UIA && control_type(list[1]) == CONTROL_HYPERLINK_UIA {
        return Some(list);
    }
    for child in list.iter() {
        if let Some(found) = address_list(walker, *child, depth + 1) {
            release_all(&list);
            return Some(found);
        }
    }
    release_all(&list);
    None
}

unsafe fn edit_button(list: &[*mut c_void]) -> *mut c_void {
    if list.len() < 3 {
        return core::ptr::null_mut();
    }
    let candidate = list[list.len() - 2];
    if control_type(candidate) == CONTROL_BUTTON_UIA {
        candidate
    } else {
        core::ptr::null_mut()
    }
}

unsafe fn find_edit_path(walker: *mut c_void, node: *mut c_void, depth: u32) -> Option<String> {
    if depth > MAX_DEPTH_UIA {
        return None;
    }
    let list = children_of(walker, node);
    let mut found = None;
    for item in list.iter() {
        if control_type(*item) == CONTROL_EDIT_UIA {
            let text = value_text(*item);
            if !text.is_empty() && std::path::Path::new(&text).is_dir() {
                found = Some(text);
                break;
            }
        }
    }
    if found.is_none() {
        for item in list.iter() {
            found = find_edit_path(walker, *item, depth + 1);
            if found.is_some() {
                break;
            }
        }
    }
    release_all(&list);
    found
}

unsafe fn edit_mode_path(walker: *mut c_void, root: *mut c_void, hwnd: HWND, button: *mut c_void) -> Option<String> {
    invoke(button);
    let mut found = None;
    for _ in 0..40 {
        Sleep(10);
        found = find_edit_path(walker, root, 0);
        if found.is_some() {
            break;
        }
    }
    PostMessageW(hwnd, WM_KEYDOWN, VK_ESCAPE_UIA as WPARAM, 0 as LPARAM);
    PostMessageW(hwnd, WM_KEYUP, VK_ESCAPE_UIA as WPARAM, 0 as LPARAM);
    found
}

pub unsafe fn folder_of_window(hwnd: HWND) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    CoInitializeEx(core::ptr::null_mut(), COINIT_APARTMENT_UIA);
    let mut automation: *mut c_void = core::ptr::null_mut();
    let mut result = None;
    if CoCreateInstance(&CLSID_AUTOMATION, core::ptr::null_mut(), CLSCTX_INPROC_SERVER_UIA, &IID_AUTOMATION, &mut automation) == 0 && !automation.is_null() {
        let from_handle: ElementFromHandleFn = core::mem::transmute(vtable_entry(automation, 6));
        let get_walker: WalkerFn = core::mem::transmute(vtable_entry(automation, 14));
        let mut root: *mut c_void = core::ptr::null_mut();
        if from_handle(automation, hwnd, &mut root) == 0 && !root.is_null() {
            let mut walker: *mut c_void = core::ptr::null_mut();
            if get_walker(automation, &mut walker) == 0 && !walker.is_null() {
                if let Some(list) = address_list(walker, root, 0) {
                    let segments = breadcrumb_segments(&list);
                    if let Some((names, gap)) = segments {
                        if gap.is_none() {
                            result = existing_dir(&names.join("\\"));
                        } else {
                            result = rebuild_path(&names, gap.unwrap());
                        }
                    }
                    if result.is_none() {
                        let button = edit_button(&list);
                        if !button.is_null() {
                            result = edit_mode_path(walker, root, hwnd, button);
                        }
                    }
                    release_all(&list);
                }
                release(walker);
            }
            release(root);
        }
        release(automation);
    }
    CoUninitialize();
    result
}

// 拆分地址栏可见层级，记录被折叠的位置
unsafe fn breadcrumb_segments(list: &[*mut c_void]) -> Option<(Vec<String>, Option<usize>)> {
    if list.len() < 4 || control_type(list[0]) != CONTROL_BUTTON_UIA {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    let mut gap: Option<usize> = None;
    for item in list.iter().skip(1) {
        let kind = control_type(*item);
        let text = element_name(*item);
        if kind == CONTROL_HYPERLINK_UIA {
            if text.is_empty() {
                return None;
            }
            names.push(text);
        } else if kind == CONTROL_BUTTON_UIA {
            if text == HIDDEN_LEVEL_TEXT {
                gap = Some(names.len());
            }
        } else {
            return None;
        }
    }
    if names.is_empty() || !names[0].ends_with(':') {
        return None;
    }
    Some((names, gap))
}

// 用配置中的目录补全被折叠的层级
fn rebuild_path(names: &[String], gap: usize) -> Option<String> {
    let paths = settings_paths()?;
    for path in paths {
        if !is_dir(&path) {
            continue;
        }
        let parts: Vec<String> = path.split('\\').map(|part| part.trim().to_string()).collect();
        if parts.len() < names.len() {
            continue;
        }
        if parts[0] != names[0] {
            continue;
        }
        let tail = &names[gap..];
        if tail.is_empty() || parts.len() < tail.len() {
            continue;
        }
        let mut ok = true;
        for (index, name) in tail.iter().enumerate() {
            if &parts[parts.len() - tail.len() + index] != name {
                ok = false;
                break;
            }
        }
        if ok {
            return Some(path);
        }
    }
    None
}

// 校验目录并补上行尾分隔符
fn existing_dir(text: &str) -> Option<String> {
    let mut path = text.to_string();
    if path.len() == 2 && path.ends_with(':') {
        path.push('\\');
    }
    if is_dir(&path) { Some(path) } else { None }
}

fn is_dir(path: &str) -> bool {
    std::path::Path::new(path).is_dir()
}

// 由配置目录推断刚切换到的子目录或上级目录
fn guess_from_session(paths: &[String], stem: &str) -> Option<String> {
    let leaf = stem.trim();
    if leaf.is_empty() {
        return None;
    }
    let mut found: Vec<String> = Vec::new();
    for path in paths {
        let child = std::path::Path::new(path).join(leaf);
        if child.is_dir() {
            push_unique(&mut found, &child.to_string_lossy());
        }
        let mut current = std::path::Path::new(path).parent();
        while let Some(parent) = current {
            if let Some(name) = parent.file_name() {
                if name.to_string_lossy().eq_ignore_ascii_case(leaf) && parent.is_dir() {
                    push_unique(&mut found, &parent.to_string_lossy());
                }
            }
            current = parent.parent();
        }
    }
    if found.len() == 1 { Some(found.remove(0)) } else { None }
}

// 读取 Arke 面板地址栏给出的当前目录
pub unsafe fn arke_folder(hwnd: HWND) -> Option<String> {
    let title = window_text(hwnd);
    let stem = title.strip_suffix(" - Arke").unwrap_or(title.as_str()).trim().to_string();
    for attempt in 0..3u32 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(35));
        }
        if let Some(paths) = settings_paths() {
            for path in &paths {
                if title_matches(&stem, path) && is_dir(path) {
                    return Some(path.clone());
                }
            }
            if let Some(guess) = guess_from_session(&paths, &stem) {
                return Some(guess);
            }
            if paths.len() == 1 && is_dir(&paths[0]) {
                return Some(paths[0].clone());
            }
        }
    }
    let result = folder_of_window(hwnd);
    result
}

// 读取窗口标题文本
unsafe fn window_text(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buffer[..len.min(buffer.len())])
}

// 解析 Arke 配置文件中的标签页目录
fn settings_paths() -> Option<Vec<String>> {
    let appdata = std::env::var_os("APPDATA")?;
    let file = std::path::Path::new(&appdata).join("Arke").join("settings.json");
    let text = std::fs::read_to_string(&file).ok()?;
    let mut paths: Vec<String> = Vec::new();
    if let Some(session) = object_inner(&text, "session") {
        push_tab_paths(session, &mut paths);
    }
    if let Some(windows) = array_inner(&text, "session_windows") {
        for window in objects_of(windows) {
            push_tab_paths(window, &mut paths);
        }
    }
    if paths.is_empty() { None } else { Some(paths) }
}

// 收集一个窗口内各标签页的目录
fn push_tab_paths(block: &str, out: &mut Vec<String>) {
    let tabs = match array_inner(block, "tabs") {
        Some(value) => value,
        None => return,
    };
    let list: Vec<String> = objects_of(tabs).iter().filter_map(|tab| tab_path(tab)).collect();
    if list.is_empty() {
        return;
    }
    let active = number_in(block, "active").unwrap_or(0).min(list.len() - 1);
    push_unique(out, &list[active]);
    for path in &list {
        push_unique(out, path);
    }
}

// 追加去重后的目录
fn push_unique(out: &mut Vec<String>, path: &str) {
    if !out.iter().any(|item| item == path) {
        out.push(path.to_string());
    }
}

// 读取单个标签页的当前窗格目录
fn tab_path(tab: &str) -> Option<String> {
    let panes = array_inner(tab, "panes")?;
    let list = strings_of(panes);
    if list.is_empty() {
        return None;
    }
    let active = number_in(tab, "active_pane").unwrap_or(0).min(list.len() - 1);
    Some(list[active].clone())
}

// 校验配置目录与窗口标题是否一致
fn title_matches(stem: &str, path: &str) -> bool {
    let leaf = leaf_of(path);
    if leaf.is_empty() || stem.is_empty() {
        return false;
    }
    let left = stem.to_lowercase();
    let right = leaf.to_lowercase();
    left == right || left.contains(&right) || right.contains(&left)
}

// 取路径最后一段
fn leaf_of(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    base.trim().to_string()
}

// 取键名对应对象的内部文本
fn object_inner<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let start = key_end(text, key)?;
    block_inner(text, start, b'{', b'}')
}

// 取键名对应数组的内部文本
fn array_inner<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let start = key_end(text, key)?;
    block_inner(text, start, b'[', b']')
}

// 定位键名结束位置
fn key_end(text: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{}\"", key);
    text.find(&needle).map(|index| index + needle.len())
}

// 取括号内文本
fn block_inner<'a>(text: &'a str, start: usize, open: u8, close: u8) -> Option<&'a str> {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < bytes.len() && bytes[index] != open {
        index += 1;
    }
    if index >= bytes.len() {
        return None;
    }
    let end = matching_end(text, index, open, close)?;
    Some(&text[index + 1..end])
}

// 查找配对括号位置
fn matching_end(text: &str, start: usize, open: u8, close: u8) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut escaped = false;
    let mut index = start;
    while index < bytes.len() {
        let byte = bytes[index];
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else if byte == b'"' {
            quoted = true;
        } else if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

// 拆分数组内的对象文本
fn objects_of(inner: &str) -> Vec<&str> {
    let bytes = inner.as_bytes();
    let mut out: Vec<&str> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            if let Some(end) = matching_end(inner, index, b'{', b'}') {
                out.push(&inner[index + 1..end]);
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    out
}

// 拆分数组内的字符串
fn strings_of(inner: &str) -> Vec<String> {
    let bytes = inner.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'"' {
            let mut end = index + 1;
            let mut escaped = false;
            while end < bytes.len() {
                if escaped {
                    escaped = false;
                } else if bytes[end] == b'\\' {
                    escaped = true;
                } else if bytes[end] == b'"' {
                    break;
                }
                end += 1;
            }
            if end >= bytes.len() {
                break;
            }
            out.push(json_unescape(&inner[index + 1..end]));
            index = end + 1;
            continue;
        }
        index += 1;
    }
    out
}

// 读取键名对应的数字
fn number_in(text: &str, key: &str) -> Option<usize> {
    let start = key_end(text, key)?;
    let bytes = text.as_bytes();
    let mut index = start;
    while index < bytes.len() && bytes[index] != b':' {
        index += 1;
    }
    index += 1;
    while index < bytes.len() && (bytes[index] as char).is_ascii_whitespace() {
        index += 1;
    }
    let mut value = 0usize;
    let mut digits = 0usize;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        value = value * 10 + (bytes[index] - b'0') as usize;
        index += 1;
        digits += 1;
    }
    if digits == 0 { None } else { Some(value) }
}


// 还原 JSON 字符串转义
fn json_unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(current) = chars.next() {
        if current != '\\' {
            out.push(current);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Ok(code) = u32::from_str_radix(&hex, 16) {
                    if let Some(value) = char::from_u32(code) {
                        out.push(value);
                    }
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}


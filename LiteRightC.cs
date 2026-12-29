using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Threading;
using Microsoft.Win32;
using Forms = System.Windows.Forms;
using MediaColor = System.Windows.Media.Color;
using MediaBrushes = System.Windows.Media.Brushes;

namespace LiteRightC
{
    internal static class NativeMethods
    {
        public const int WH_MOUSE_LL = 14;
        public const int WH_KEYBOARD_LL = 13;

        public const int WM_LBUTTONDOWN = 0x0201;
        public const int WM_LBUTTONUP = 0x0202;
        public const int WM_RBUTTONDOWN = 0x0204;
        public const int WM_RBUTTONUP = 0x0205;
        public const int WM_MBUTTONDOWN = 0x0207;
        public const int WM_KEYDOWN = 0x0100;
        public const int WM_SYSKEYDOWN = 0x0104;

        public const uint LLMHF_INJECTED = 0x00000001;

        public const int GWL_EXSTYLE = -20;
        public const int WS_EX_TOOLWINDOW = 0x00000080;
        public const int WS_EX_NOACTIVATE = 0x08000000;

        public const uint SWP_NOSIZE = 0x0001;
        public const uint SWP_NOMOVE = 0x0002;
        public const uint SWP_NOZORDER = 0x0004;
        public const uint SWP_NOACTIVATE = 0x0010;
        public const uint SWP_SHOWWINDOW = 0x0040;

        public static readonly IntPtr HWND_TOPMOST = new IntPtr(-1);

        public const uint GA_ROOT = 2;

        public const int VK_LBUTTON = 0x01;
        public const int VK_SHIFT = 0x10;
        public const int VK_ESCAPE = 0x1B;

        // Avoid F16 (0x7F) & F17 (0x80) due to Windows Terminal Issue #14907
        public const ushort VK_F13 = 0x7C; // Paste
        public const ushort VK_F14 = 0x7D; // Split Right (DuplicatePaneRight)
        public const ushort VK_F15 = 0x7E; // Split Down (DuplicatePaneDown)
        public const ushort VK_F18 = 0x81; // Close Pane
        public const ushort VK_F19 = 0x82; // Resize Left
        public const ushort VK_F20 = 0x83; // Resize Right
        public const ushort VK_F21 = 0x84; // Resize Up
        public const ushort VK_F22 = 0x85; // Resize Down

        public const uint INPUT_MOUSE = 0;
        public const uint INPUT_KEYBOARD = 1;
        public const uint KEYEVENTF_KEYUP = 0x0002;

        public const uint MOUSEEVENTF_MOVE = 0x0001;
        public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
        public const uint MOUSEEVENTF_LEFTUP = 0x0004;
        public const uint MOUSEEVENTF_ABSOLUTE = 0x8000;
        public const uint MOUSEEVENTF_VIRTUALDESK = 0x4000;

        public const int SM_XVIRTUALSCREEN = 76;
        public const int SM_YVIRTUALSCREEN = 77;
        public const int SM_CXVIRTUALSCREEN = 78;
        public const int SM_CYVIRTUALSCREEN = 79;

        public const uint EVENT_SYSTEM_FOREGROUND = 0x0003;
        public const uint EVENT_SYSTEM_MINIMIZESTART = 0x0016;
        public const uint EVENT_SYSTEM_MINIMIZEEND = 0x0017;
        public const uint EVENT_OBJECT_LOCATIONCHANGE = 0x800B;
        public const uint WINEVENT_OUTOFCONTEXT = 0x0000;
        public const uint WINEVENT_SKIPOWNPROCESS = 0x0002;

        public const uint MONITOR_DEFAULTTONEAREST = 2;
        public const int MDT_EFFECTIVE_DPI = 0;

        public static readonly IntPtr DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = new IntPtr(-4);

        public delegate IntPtr HookProc(int nCode, IntPtr wParam, IntPtr lParam);
        public delegate void WinEventDelegate(
            IntPtr hWinEventHook, uint eventType, IntPtr hwnd,
            int idObject, int idChild, uint dwEventThread, uint dwmsEventTime);

        [StructLayout(LayoutKind.Sequential)]
        public struct POINT
        {
            public int X;
            public int Y;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct RECT
        {
            public int Left;
            public int Top;
            public int Right;
            public int Bottom;

            public int Width { get { return Right - Left; } }
            public int Height { get { return Bottom - Top; } }

            public bool Contains(int x, int y)
            {
                return x >= Left && x <= Right && y >= Top && y <= Bottom;
            }
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct MSLLHOOKSTRUCT
        {
            public POINT pt;
            public uint mouseData;
            public uint flags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct KBDLLHOOKSTRUCT
        {
            public uint vkCode;
            public uint scanCode;
            public uint flags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct MONITORINFO
        {
            public uint cbSize;
            public RECT rcMonitor;
            public RECT rcWork;
            public uint dwFlags;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct INPUT
        {
            public uint type;
            public InputUnion u;
        }

        [StructLayout(LayoutKind.Explicit)]
        public struct InputUnion
        {
            [FieldOffset(0)]
            public MOUSEINPUT mi;
            [FieldOffset(0)]
            public KEYBDINPUT ki;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct MOUSEINPUT
        {
            public int dx;
            public int dy;
            public uint mouseData;
            public uint dwFlags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct KEYBDINPUT
        {
            public ushort wVk;
            public ushort wScan;
            public uint dwFlags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [DllImport("user32.dll", SetLastError = true)]
        public static extern IntPtr SetWindowsHookEx(int idHook, HookProc lpfn, IntPtr hMod, uint dwThreadId);

        [DllImport("user32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool UnhookWindowsHookEx(IntPtr hhk);

        [DllImport("user32.dll")]
        public static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        public static extern IntPtr GetModuleHandle(string lpModuleName);

        [DllImport("user32.dll")]
        public static extern IntPtr WindowFromPoint(POINT point);

        [DllImport("user32.dll")]
        public static extern IntPtr GetAncestor(IntPtr hwnd, uint gaFlags);

        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

        [DllImport("user32.dll")]
        public static extern IntPtr GetForegroundWindow();

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool IsIconic(IntPtr hWnd);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool IsWindowVisible(IntPtr hWnd);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetCursorPos(out POINT lpPoint);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetCursorPos(int X, int Y);

        [DllImport("user32.dll")]
        public static extern short GetAsyncKeyState(int vKey);

        [DllImport("user32.dll")]
        public static extern int GetWindowLong(IntPtr hWnd, int nIndex);

        [DllImport("user32.dll")]
        public static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);

        [DllImport("user32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);

        [DllImport("user32.dll", SetLastError = true)]
        public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);

        [DllImport("user32.dll")]
        public static extern uint MapVirtualKey(uint uCode, uint uMapType);

        [DllImport("user32.dll")]
        public static extern IntPtr SetWinEventHook(
            uint eventMin, uint eventMax, IntPtr hmodWinEventProc,
            WinEventDelegate lpfnWinEventProc, uint idProcess, uint idThread, uint dwFlags);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool UnhookWinEvent(IntPtr hWinEventHook);

        [DllImport("user32.dll")]
        public static extern IntPtr MonitorFromPoint(POINT pt, uint dwFlags);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFO lpmi);

        [DllImport("shcore.dll")]
        public static extern int GetDpiForMonitor(IntPtr hmonitor, int dpiType, out uint dpiX, out uint dpiY);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetProcessDpiAwarenessContext(IntPtr value);

        [DllImport("user32.dll")]
        public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

        [DllImport("user32.dll")]
        public static extern int GetSystemMetrics(int nIndex);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool DestroyIcon(IntPtr hIcon);

        public static string GetWindowClassName(IntPtr hwnd)
        {
            if (hwnd == IntPtr.Zero) return string.Empty;
            StringBuilder sb = new StringBuilder(128);
            int len = GetClassName(hwnd, sb, sb.Capacity);
            return len > 0 ? sb.ToString() : string.Empty;
        }

        public static bool IsWindowsTerminal(IntPtr hwnd)
        {
            if (hwnd == IntPtr.Zero) return false;
            return string.Equals(GetWindowClassName(hwnd), "CASCADIA_HOSTING_WINDOW_CLASS", StringComparison.Ordinal);
        }

        public static double GetDpiScaleAtPoint(int x, int y)
        {
            try
            {
                POINT pt;
                pt.X = x;
                pt.Y = y;
                IntPtr mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                if (mon != IntPtr.Zero)
                {
                    uint dx, dy;
                    if (GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, out dx, out dy) == 0 && dx > 0)
                    {
                        return dx / 96.0;
                    }
                }
            }
            catch { }
            return 1.0;
        }

        public static void SendVirtualKey(ushort vk)
        {
            ushort scan = (ushort)MapVirtualKey(vk, 0);
            INPUT[] inputs = new INPUT[2];

            inputs[0].type = INPUT_KEYBOARD;
            inputs[0].u.ki.wVk = vk;
            inputs[0].u.ki.wScan = scan;
            inputs[0].u.ki.dwFlags = 0;

            inputs[1].type = INPUT_KEYBOARD;
            inputs[1].u.ki.wVk = vk;
            inputs[1].u.ki.wScan = scan;
            inputs[1].u.ki.dwFlags = KEYEVENTF_KEYUP;

            SendInput((uint)inputs.Length, inputs, Marshal.SizeOf(typeof(INPUT)));
        }

        public static void ClickAndRestore(int clickX, int clickY)
        {
            POINT orig;
            bool hadOrig = GetCursorPos(out orig);

            int vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            int vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            int vw = Math.Max(1, GetSystemMetrics(SM_CXVIRTUALSCREEN));
            int vh = Math.Max(1, GetSystemMetrics(SM_CYVIRTUALSCREEN));

            int absX = (int)Math.Round(((clickX - vx) * 65535.0) / Math.Max(1, vw - 1));
            int absY = (int)Math.Round(((clickY - vy) * 65535.0) / Math.Max(1, vh - 1));

            INPUT[] inputs = new INPUT[3];
            inputs[0].type = INPUT_MOUSE;
            inputs[0].u.mi.dx = absX;
            inputs[0].u.mi.dy = absY;
            inputs[0].u.mi.dwFlags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;

            inputs[1].type = INPUT_MOUSE;
            inputs[1].u.mi.dx = absX;
            inputs[1].u.mi.dy = absY;
            inputs[1].u.mi.dwFlags = MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;

            inputs[2].type = INPUT_MOUSE;
            inputs[2].u.mi.dx = absX;
            inputs[2].u.mi.dy = absY;
            inputs[2].u.mi.dwFlags = MOUSEEVENTF_LEFTUP | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;

            SendInput((uint)inputs.Length, inputs, Marshal.SizeOf(typeof(INPUT)));

            if (hadOrig)
            {
                SetCursorPos(orig.X, orig.Y);
            }
        }

        public static bool IsShiftHeld()
        {
            return (GetAsyncKeyState(VK_SHIFT) & 0x8000) != 0;
        }

        public static void ApplyNoActivateStyle(Window w)
        {
            IntPtr hwnd = new WindowInteropHelper(w).Handle;
            if (hwnd != IntPtr.Zero)
            {
                int ex = GetWindowLong(hwnd, GWL_EXSTYLE);
                SetWindowLong(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW);
            }
        }
    }

    // Minimal leak-free native COM UIA3 interop (zero UIAutomationClient.dll leaks)
    internal static class Uia3
    {
        public const int TreeScope_Descendants = 4;
        public const int UIA_BoundingRectanglePropertyId = 30001;
        public const int UIA_HasKeyboardFocusPropertyId = 30008;
        public const int UIA_ClassNamePropertyId = 30012;
        public const int UIA_IsOffscreenPropertyId = 30022;

        [ComImport, Guid("ff48dba4-60ef-4201-aa87-54103eef594e")]
        private class CUIAutomationClass { }

        [ComImport, Guid("352ffba8-0973-437c-a61f-f64cafd81df9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IUIAutomationCondition { }

        [ComImport, Guid("14314595-b4bc-4055-95f2-58f2e42c9855"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IUIAutomationElementArray
        {
            int Length { get; }
            IUIAutomationElement GetElement(int index);
        }

        [ComImport, Guid("b32a92b5-bc25-4078-9c08-d7ee95c48e03"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IUIAutomationCacheRequest
        {
            void AddProperty(int propertyId);
            void AddPattern(int patternId);
            IUIAutomationCacheRequest Clone();
            int TreeScope { get; set; }
            IUIAutomationCondition TreeFilter { get; set; }
            int AutomationElementMode { get; set; }
        }

        [ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IUIAutomationElement
        {
            void SetFocus();
            [return: MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)]
            int[] GetRuntimeId();
            IUIAutomationElement FindFirst(int scope, IUIAutomationCondition condition);
            IUIAutomationElementArray FindAll(int scope, IUIAutomationCondition condition);
            IUIAutomationElement FindFirstBuildCache(int scope, IUIAutomationCondition condition, IUIAutomationCacheRequest cacheRequest);
            IUIAutomationElementArray FindAllBuildCache(int scope, IUIAutomationCondition condition, IUIAutomationCacheRequest cacheRequest);
            IUIAutomationElement BuildUpdatedCache(IUIAutomationCacheRequest cacheRequest);
            object GetCurrentPropertyValue(int propertyId);
            object GetCurrentPropertyValueEx(int propertyId, int ignoreDefaultValue);
            object GetCachedPropertyValue(int propertyId);
            object GetCachedPropertyValueEx(int propertyId, int ignoreDefaultValue);
            IntPtr GetCurrentPatternAs(int patternId, ref Guid riid);
            IntPtr GetCachedPatternAs(int patternId, ref Guid riid);
            [return: MarshalAs(UnmanagedType.IUnknown)]
            object GetCurrentPattern(int patternId);
            [return: MarshalAs(UnmanagedType.IUnknown)]
            object GetCachedPattern(int patternId);
            IUIAutomationElement GetCachedParent();
            IUIAutomationElementArray GetCachedChildren();
            int CurrentProcessId { get; }
            int CurrentControlType { get; }
            string CurrentLocalizedControlType { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentName { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentAcceleratorKey { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentAccessKey { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CurrentHasKeyboardFocus { get; }
            int CurrentIsKeyboardFocusable { get; }
            int CurrentIsEnabled { get; }
            string CurrentAutomationId { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentClassName { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentHelpText { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CurrentCulture { get; }
            int CurrentIsControlElement { get; }
            int CurrentIsContentElement { get; }
            int CurrentIsPassword { get; }
            IntPtr CurrentNativeWindowHandle { get; }
            string CurrentItemType { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CurrentIsOffscreen { get; }
            int CurrentOrientation { get; }
            string CurrentFrameworkId { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CurrentIsRequiredForForm { get; }
            string CurrentItemStatus { [return: MarshalAs(UnmanagedType.BStr)] get; }
            NativeMethods.RECT CurrentBoundingRectangle { get; }
            IUIAutomationElement CurrentLabeledBy { get; }
            string CurrentAriaRole { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CurrentAriaProperties { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CurrentIsDataValidForForm { get; }
            IUIAutomationElementArray CurrentControllerFor { get; }
            IUIAutomationElementArray CurrentDescribedBy { get; }
            IUIAutomationElementArray CurrentFlowsTo { get; }
            string CurrentProviderDescription { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CachedProcessId { get; }
            int CachedControlType { get; }
            string CachedLocalizedControlType { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CachedName { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CachedAcceleratorKey { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CachedAccessKey { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CachedHasKeyboardFocus { get; }
            int CachedIsKeyboardFocusable { get; }
            int CachedIsEnabled { get; }
            string CachedAutomationId { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CachedClassName { [return: MarshalAs(UnmanagedType.BStr)] get; }
            string CachedHelpText { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CachedCulture { get; }
            int CachedIsControlElement { get; }
            int CachedIsContentElement { get; }
            int CachedIsPassword { get; }
            IntPtr CachedNativeWindowHandle { get; }
            string CachedItemType { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CachedIsOffscreen { get; }
            int CachedOrientation { get; }
            string CachedFrameworkId { [return: MarshalAs(UnmanagedType.BStr)] get; }
            int CachedIsRequiredForForm { get; }
            string CachedItemStatus { [return: MarshalAs(UnmanagedType.BStr)] get; }
            NativeMethods.RECT CachedBoundingRectangle { get; }
        }

        [ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IUIAutomation
        {
            int CompareElements(IUIAutomationElement el1, IUIAutomationElement el2);
            int CompareRuntimeIds([MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)] int[] runtimeId1, [MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)] int[] runtimeId2);
            IUIAutomationElement GetRootElement();
            IUIAutomationElement ElementFromHandle(IntPtr hwnd);
            IUIAutomationElement ElementFromPoint(NativeMethods.POINT pt);
            IUIAutomationElement GetFocusedElement();
            IUIAutomationElement GetRootElementBuildCache(IUIAutomationCacheRequest cacheRequest);
            IUIAutomationElement ElementFromHandleBuildCache(IntPtr hwnd, IUIAutomationCacheRequest cacheRequest);
            IUIAutomationElement ElementFromPointBuildCache(NativeMethods.POINT pt, IUIAutomationCacheRequest cacheRequest);
            IUIAutomationElement GetFocusedElementBuildCache(IUIAutomationCacheRequest cacheRequest);
            IntPtr CreateTreeWalker(IUIAutomationCondition pCondition);
            IntPtr ControlViewWalker { get; }
            IntPtr ContentViewWalker { get; }
            IntPtr RawViewWalker { get; }
            IUIAutomationCondition RawViewCondition { get; }
            IUIAutomationCondition ControlViewCondition { get; }
            IUIAutomationCondition ContentViewCondition { get; }
            IUIAutomationCacheRequest CreateCacheRequest();
            IUIAutomationCondition CreateTrueCondition();
            IUIAutomationCondition CreateFalseCondition();
            IUIAutomationCondition CreatePropertyCondition(int propertyId, [MarshalAs(UnmanagedType.Struct)] object value);
        }

        private static IUIAutomation _automation;
        private static IUIAutomationCondition _termControlCondition;
        private static IUIAutomationCacheRequest _paneCacheRequest;

        public static void EnsureInitialized()
        {
            if (_automation != null) return;
            _automation = (IUIAutomation)new CUIAutomationClass();
            _termControlCondition = _automation.CreatePropertyCondition(UIA_ClassNamePropertyId, "TermControl");
            _paneCacheRequest = _automation.CreateCacheRequest();
            _paneCacheRequest.AddProperty(UIA_BoundingRectanglePropertyId);
            _paneCacheRequest.AddProperty(UIA_HasKeyboardFocusPropertyId);
            _paneCacheRequest.AddProperty(UIA_IsOffscreenPropertyId);
        }

        public static void Release(object comObj)
        {
            if (comObj != null && Marshal.IsComObject(comObj))
            {
                try { Marshal.FinalReleaseComObject(comObj); } catch { }
            }
        }

        public static List<PaneInfo> FindPanes(IntPtr wtHwnd)
        {
            List<PaneInfo> list = new List<PaneInfo>();
            if (wtHwnd == IntPtr.Zero) return list;

            IUIAutomationElement root = null;
            IUIAutomationElementArray arr = null;
            try
            {
                EnsureInitialized();
                root = _automation.ElementFromHandle(wtHwnd);
                if (root == null) return list;

                arr = root.FindAllBuildCache(TreeScope_Descendants, _termControlCondition, _paneCacheRequest);
                if (arr == null) return list;

                int count = arr.Length;
                for (int i = 0; i < count; i++)
                {
                    IUIAutomationElement el = null;
                    try
                    {
                        el = arr.GetElement(i);
                        if (el == null) continue;
                        if (el.CachedIsOffscreen != 0) continue;

                        NativeMethods.RECT r = el.CachedBoundingRectangle;
                        if (r.Width < 24 || r.Height < 24) continue;
                        if (r.Left < -10000 || r.Top < -10000) continue;

                        PaneInfo pi = new PaneInfo();
                        pi.Index = list.Count;
                        pi.Rect = r;
                        pi.HasFocus = (el.CachedHasKeyboardFocus != 0);
                        list.Add(pi);
                    }
                    catch { }
                    finally
                    {
                        Release(el);
                    }
                }
            }
            catch { }
            finally
            {
                Release(arr);
                Release(root);
            }

            return list;
        }

        public static bool FocusPaneByRect(IntPtr wtHwnd, NativeMethods.RECT targetRect)
        {
            if (wtHwnd == IntPtr.Zero) return false;

            IUIAutomationElement root = null;
            IUIAutomationElementArray arr = null;
            try
            {
                EnsureInitialized();
                root = _automation.ElementFromHandle(wtHwnd);
                if (root == null) return false;

                arr = root.FindAllBuildCache(TreeScope_Descendants, _termControlCondition, _paneCacheRequest);
                if (arr == null) return false;

                int cx = (targetRect.Left + targetRect.Right) / 2;
                int cy = (targetRect.Top + targetRect.Bottom) / 2;

                int count = arr.Length;
                for (int i = 0; i < count; i++)
                {
                    IUIAutomationElement el = null;
                    try
                    {
                        el = arr.GetElement(i);
                        if (el == null) continue;
                        NativeMethods.RECT r = el.CachedBoundingRectangle;
                        if (r.Contains(cx, cy))
                        {
                            if (el.CachedHasKeyboardFocus == 0)
                            {
                                el.SetFocus();
                            }
                            return (el.CurrentHasKeyboardFocus != 0);
                        }
                    }
                    catch { }
                    finally
                    {
                        Release(el);
                    }
                }
            }
            catch { }
            finally
            {
                Release(arr);
                Release(root);
            }
            return false;
        }

        public static void Dispose()
        {
            Release(_paneCacheRequest);
            _paneCacheRequest = null;
            Release(_termControlCondition);
            _termControlCondition = null;
            Release(_automation);
            _automation = null;
        }
    }

    internal class PaneInfo
    {
        public int Index;
        public NativeMethods.RECT Rect;
        public bool HasFocus;
    }

    internal class DividerInfo
    {
        public bool IsVertical; // true = vertical line separating Left/Right panes
        public int Center;      // X if vertical, Y if horizontal
        public int Start;       // Top if vertical, Left if horizontal
        public int End;         // Bottom if vertical, Right if horizontal
        public int SpanSize;    // Total width (vertical) or height (horizontal) of the pair
        public PaneInfo FirstPane;  // Left or Top
        public PaneInfo SecondPane; // Right or Bottom
        public bool FirstHasOuterNeighbor;
        public bool SecondHasOuterNeighbor;
    }

    internal class TerminalSnapshot
    {
        public IntPtr Hwnd;
        public NativeMethods.RECT WindowRect;
        public List<PaneInfo> Panes = new List<PaneInfo>();
        public List<DividerInfo> Dividers = new List<DividerInfo>();
    }

    internal static class PaneInspector
    {
        public static TerminalSnapshot Inspect(IntPtr wtHwnd)
        {
            TerminalSnapshot snap = new TerminalSnapshot();
            snap.Hwnd = wtHwnd;

            if (wtHwnd == IntPtr.Zero || !NativeMethods.IsWindowVisible(wtHwnd) || NativeMethods.IsIconic(wtHwnd))
                return snap;

            NativeMethods.RECT winRect;
            if (!NativeMethods.GetWindowRect(wtHwnd, out winRect))
                return snap;
            snap.WindowRect = winRect;

            snap.Panes = Uia3.FindPanes(wtHwnd);
            BuildDividers(snap);
            return snap;
        }

        private static void BuildDividers(TerminalSnapshot snap)
        {
            List<PaneInfo> panes = snap.Panes;
            if (panes.Count < 2) return;

            const int MaxGap = 24;
            const int MinOverlap = 24;

            for (int i = 0; i < panes.Count; i++)
            {
                for (int j = 0; j < panes.Count; j++)
                {
                    if (i == j) continue;
                    PaneInfo a = panes[i];
                    PaneInfo b = panes[j];

                    // Vertical divider: a is immediately left of b
                    int hGap = b.Rect.Left - a.Rect.Right;
                    if (hGap >= -2 && hGap <= MaxGap)
                    {
                        int ovTop = Math.Max(a.Rect.Top, b.Rect.Top);
                        int ovBot = Math.Min(a.Rect.Bottom, b.Rect.Bottom);
                        if (ovBot - ovTop >= MinOverlap)
                        {
                            DividerInfo d = new DividerInfo();
                            d.IsVertical = true;
                            d.Center = (a.Rect.Right + b.Rect.Left) / 2;
                            d.Start = ovTop;
                            d.End = ovBot;
                            d.SpanSize = Math.Max(100, b.Rect.Right - a.Rect.Left);
                            d.FirstPane = a;
                            d.SecondPane = b;
                            snap.Dividers.Add(d);
                        }
                    }

                    // Horizontal divider: a is immediately above b
                    int vGap = b.Rect.Top - a.Rect.Bottom;
                    if (vGap >= -2 && vGap <= MaxGap)
                    {
                        int ovLeft = Math.Max(a.Rect.Left, b.Rect.Left);
                        int ovRight = Math.Min(a.Rect.Right, b.Rect.Right);
                        if (ovRight - ovLeft >= MinOverlap)
                        {
                            DividerInfo d = new DividerInfo();
                            d.IsVertical = false;
                            d.Center = (a.Rect.Bottom + b.Rect.Top) / 2;
                            d.Start = ovLeft;
                            d.End = ovRight;
                            d.SpanSize = Math.Max(100, b.Rect.Bottom - a.Rect.Top);
                            d.FirstPane = a;
                            d.SecondPane = b;
                            snap.Dividers.Add(d);
                        }
                    }
                }
            }

            foreach (DividerInfo d in snap.Dividers)
            {
                if (d.IsVertical)
                {
                    d.FirstHasOuterNeighbor = HasNeighborOnSide(panes, d.FirstPane, -1, 0);
                    d.SecondHasOuterNeighbor = HasNeighborOnSide(panes, d.SecondPane, 1, 0);
                }
                else
                {
                    d.FirstHasOuterNeighbor = HasNeighborOnSide(panes, d.FirstPane, 0, -1);
                    d.SecondHasOuterNeighbor = HasNeighborOnSide(panes, d.SecondPane, 0, 1);
                }
            }
        }

        private static bool HasNeighborOnSide(List<PaneInfo> panes, PaneInfo target, int dx, int dy)
        {
            const int MaxGap = 24;
            foreach (PaneInfo other in panes)
            {
                if (other == target) continue;
                if (dx < 0)
                {
                    int gap = target.Rect.Left - other.Rect.Right;
                    int ov = Math.Min(target.Rect.Bottom, other.Rect.Bottom) - Math.Max(target.Rect.Top, other.Rect.Top);
                    if (gap >= -2 && gap <= MaxGap && ov >= 20) return true;
                }
                else if (dx > 0)
                {
                    int gap = other.Rect.Left - target.Rect.Right;
                    int ov = Math.Min(target.Rect.Bottom, other.Rect.Bottom) - Math.Max(target.Rect.Top, other.Rect.Top);
                    if (gap >= -2 && gap <= MaxGap && ov >= 20) return true;
                }
                else if (dy < 0)
                {
                    int gap = target.Rect.Top - other.Rect.Bottom;
                    int ov = Math.Min(target.Rect.Right, other.Rect.Right) - Math.Max(target.Rect.Left, other.Rect.Left);
                    if (gap >= -2 && gap <= MaxGap && ov >= 20) return true;
                }
                else if (dy > 0)
                {
                    int gap = other.Rect.Top - target.Rect.Bottom;
                    int ov = Math.Min(target.Rect.Right, other.Rect.Right) - Math.Max(target.Rect.Left, other.Rect.Left);
                    if (gap >= -2 && gap <= MaxGap && ov >= 20) return true;
                }
            }
            return false;
        }

        public static void EnsurePaneFocused(IntPtr wtHwnd, PaneInfo pane)
        {
            if (wtHwnd == IntPtr.Zero || pane == null) return;
            if (pane.HasFocus) return;
            if (Uia3.FocusPaneByRect(wtHwnd, pane.Rect)) return;

            int cx = pane.Rect.Left + Math.Min(16, Math.Max(4, pane.Rect.Width / 4));
            int cy = pane.Rect.Top + Math.Min(16, Math.Max(4, pane.Rect.Height / 4));
            NativeMethods.ClickAndRestore(cx, cy);
        }
    }

    internal static class ThemeHelper
    {
        private static int _lastCheckTick;
        private static bool _cachedDark;

        public static bool IsDarkTheme()
        {
            int now = Environment.TickCount;
            if (_lastCheckTick != 0 && unchecked(now - _lastCheckTick) < 3000)
                return _cachedDark;

            _lastCheckTick = now;
            _cachedDark = DetectDarkTheme();
            return _cachedDark;
        }

        private static bool DetectDarkTheme()
        {
            try
            {
                string settingsPath = System.IO.Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                    @"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json");

                if (File.Exists(settingsPath))
                {
                    string json = File.ReadAllText(settingsPath);
                    Match m = Regex.Match(json, "\"theme\"\\s*:\\s*\"([^\"]+)\"");
                    if (m.Success)
                    {
                        string themeName = m.Groups[1].Value;
                        if (string.Equals(themeName, "light", StringComparison.OrdinalIgnoreCase) ||
                            themeName.IndexOf("Latte", StringComparison.OrdinalIgnoreCase) >= 0 ||
                            themeName.IndexOf("Light", StringComparison.OrdinalIgnoreCase) >= 0)
                            return false;

                        if (string.Equals(themeName, "dark", StringComparison.OrdinalIgnoreCase) ||
                            themeName.IndexOf("Mocha", StringComparison.OrdinalIgnoreCase) >= 0 ||
                            themeName.IndexOf("Macchiato", StringComparison.OrdinalIgnoreCase) >= 0 ||
                            themeName.IndexOf("Frappe", StringComparison.OrdinalIgnoreCase) >= 0 ||
                            themeName.IndexOf("Dark", StringComparison.OrdinalIgnoreCase) >= 0)
                            return true;
                    }
                }
            }
            catch { }

            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"))
                {
                    if (key != null)
                    {
                        object v = key.GetValue("AppsUseLightTheme");
                        if (v is int && (int)v == 0) return true;
                    }
                }
            }
            catch { }

            return false;
        }
    }

    internal enum QuickAction
    {
        Paste,
        SplitRight,
        SplitDown,
        ClosePane,
        MoreMenu
    }

    internal class FloatingMenuWindow : Window
    {
        public event Action<QuickAction> ActionSelected;

        private const double ShadowPadLeft = 14;
        private const double ShadowPadTop = 10;
        private const double ShadowPadRight = 14;
        private const double ShadowPadBottom = 16;

        private readonly Border _card;
        private readonly StackPanel _panel;
        private bool _isDark;
        private double _lastScale = 1.0;
        private readonly List<Button> _buttons = new List<Button>();
        private Button _pressedButton;

        public FloatingMenuWindow()
        {
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = MediaBrushes.Transparent;
            ShowInTaskbar = false;
            ShowActivated = false;
            Topmost = true;
            ResizeMode = ResizeMode.NoResize;
            SizeToContent = SizeToContent.WidthAndHeight;
            Focusable = false;

            Grid root = new Grid();
            root.Margin = new Thickness(ShadowPadLeft, ShadowPadTop, ShadowPadRight, ShadowPadBottom);

            _card = new Border();
            _card.CornerRadius = new CornerRadius(8);
            _card.BorderThickness = new Thickness(1);
            _card.Padding = new Thickness(4);
            _card.Effect = new DropShadowEffect
            {
                Color = Colors.Black,
                BlurRadius = 16,
                ShadowDepth = 4,
                Direction = 270,
                Opacity = 0.16
            };

            _panel = new StackPanel();
            _panel.Orientation = Orientation.Horizontal;
            _card.Child = _panel;
            root.Children.Add(_card);
            Content = root;

            SourceInitialized += delegate { NativeMethods.ApplyNoActivateStyle(this); };

            RebuildButtons(ThemeHelper.IsDarkTheme());
        }

        public void SyncTheme()
        {
            bool dark = ThemeHelper.IsDarkTheme();
            if (dark != _isDark)
            {
                RebuildButtons(dark);
            }
        }

        private static SolidColorBrush FrozenBrush(byte a, byte r, byte g, byte b)
        {
            SolidColorBrush br = new SolidColorBrush(MediaColor.FromArgb(a, r, g, b));
            br.Freeze();
            return br;
        }

        private void RebuildButtons(bool dark)
        {
            _isDark = dark;
            _panel.Children.Clear();
            _buttons.Clear();

            if (dark)
            {
                _card.Background = FrozenBrush(0xFF, 0x2B, 0x2D, 0x3A);
                _card.BorderBrush = FrozenBrush(0x28, 0xFF, 0xFF, 0xFF);
            }
            else
            {
                _card.Background = FrozenBrush(0xFF, 0xFC, 0xFC, 0xFD);
                _card.BorderBrush = FrozenBrush(0x1E, 0x00, 0x00, 0x00);
            }

            SolidColorBrush iconBrush = dark
                ? FrozenBrush(0xFF, 0xE2, 0xE6, 0xF5)
                : FrozenBrush(0xFF, 0x2B, 0x2F, 0x3A);

            SolidColorBrush hoverBg = dark
                ? FrozenBrush(0x18, 0xFF, 0xFF, 0xFF)
                : FrozenBrush(0x0E, 0x00, 0x00, 0x00);

            SolidColorBrush pressBg = dark
                ? FrozenBrush(0x26, 0xFF, 0xFF, 0xFF)
                : FrozenBrush(0x18, 0x00, 0x00, 0x00);

            SolidColorBrush closeHoverBg = dark
                ? FrozenBrush(0x35, 0xF3, 0x8B, 0xA8)
                : FrozenBrush(0x1E, 0xD2, 0x0F, 0x39);

            SolidColorBrush closeHoverIcon = dark
                ? FrozenBrush(0xFF, 0xF3, 0x8B, 0xA8)
                : FrozenBrush(0xFF, 0xD2, 0x0F, 0x39);

            _panel.Children.Add(CreateIconButton(
                BuildCustomPasteIcon(dark), "粘贴", QuickAction.Paste, hoverBg, pressBg, iconBrush, null, false));

            _panel.Children.Add(CreateSeparator(dark));

            _panel.Children.Add(CreateIconButton(
                BuildSplitRightIcon(iconBrush), "左右拆分", QuickAction.SplitRight, hoverBg, pressBg, iconBrush, null, false));

            _panel.Children.Add(CreateIconButton(
                BuildSplitDownIcon(iconBrush), "上下拆分", QuickAction.SplitDown, hoverBg, pressBg, iconBrush, null, false));

            _panel.Children.Add(CreateSeparator(dark));

            _panel.Children.Add(CreateIconButton(
                BuildCloseIcon(iconBrush), "关闭当前窗格", QuickAction.ClosePane, closeHoverBg, closeHoverBg, iconBrush, closeHoverIcon, true));

            _panel.Children.Add(CreateIconButton(
                BuildMoreIcon(iconBrush), "更多", QuickAction.MoreMenu, hoverBg, pressBg, iconBrush, null, false));
        }

        private UIElement CreateSeparator(bool dark)
        {
            Border sep = new Border();
            sep.Width = 1;
            sep.Height = 16;
            sep.Margin = new Thickness(3, 0, 3, 0);
            sep.VerticalAlignment = VerticalAlignment.Center;
            sep.Background = dark
                ? FrozenBrush(0x22, 0xFF, 0xFF, 0xFF)
                : FrozenBrush(0x18, 0x00, 0x00, 0x00);
            return sep;
        }

        private Button CreateIconButton(
            UIElement icon,
            string tooltipText,
            QuickAction action,
            SolidColorBrush hoverBg,
            SolidColorBrush pressBg,
            SolidColorBrush normalIconBrush,
            SolidColorBrush hoverIconBrush,
            bool isDanger)
        {
            Button btn = new Button();
            btn.Width = 34;
            btn.Height = 32;
            btn.Margin = new Thickness(1, 0, 1, 0);
            btn.Padding = new Thickness(0);
            btn.Focusable = false;
            btn.Cursor = Cursors.Hand;
            btn.Background = MediaBrushes.Transparent;
            btn.BorderThickness = new Thickness(0);
            btn.Content = icon;

            ToolTip tt = new ToolTip();
            tt.Content = tooltipText;
            tt.Placement = PlacementMode.Bottom;
            tt.VerticalOffset = 6;
            btn.ToolTip = tt;
            ToolTipService.SetInitialShowDelay(btn, 220);
            ToolTipService.SetBetweenShowDelay(btn, 80);

            ControlTemplate tpl = new ControlTemplate(typeof(Button));
            FrameworkElementFactory bd = new FrameworkElementFactory(typeof(Border));
            bd.Name = "Bd";
            bd.SetValue(Border.CornerRadiusProperty, new CornerRadius(5));
            bd.SetValue(Border.BackgroundProperty, MediaBrushes.Transparent);
            bd.SetValue(Border.SnapsToDevicePixelsProperty, true);

            FrameworkElementFactory cp = new FrameworkElementFactory(typeof(ContentPresenter));
            cp.SetValue(ContentPresenter.HorizontalAlignmentProperty, HorizontalAlignment.Center);
            cp.SetValue(ContentPresenter.VerticalAlignmentProperty, VerticalAlignment.Center);
            bd.AppendChild(cp);
            tpl.VisualTree = bd;
            btn.Template = tpl;

            btn.MouseEnter += delegate
            {
                Border b = btn.Template.FindName("Bd", btn) as Border;
                if (b != null) b.Background = hoverBg;
                if (isDanger && hoverIconBrush != null)
                    SetIconStroke(btn.Content, hoverIconBrush);
            };

            btn.MouseLeave += delegate
            {
                if (_pressedButton == btn) _pressedButton = null;
                Border b = btn.Template.FindName("Bd", btn) as Border;
                if (b != null) b.Background = MediaBrushes.Transparent;
                if (isDanger)
                    SetIconStroke(btn.Content, normalIconBrush);
            };

            btn.PreviewMouseLeftButtonDown += delegate(object s, MouseButtonEventArgs e)
            {
                e.Handled = true;
                _pressedButton = btn;
                Border b = btn.Template.FindName("Bd", btn) as Border;
                if (b != null) b.Background = pressBg;
            };

            btn.PreviewMouseLeftButtonUp += delegate(object s, MouseButtonEventArgs e)
            {
                e.Handled = true;
                if (_pressedButton == btn)
                {
                    _pressedButton = null;
                    Action<QuickAction> handler = ActionSelected;
                    if (handler != null) handler(action);
                }
            };

            _buttons.Add(btn);
            return btn;
        }

        private static void SetIconStroke(object content, SolidColorBrush brush)
        {
            Viewbox vb = content as Viewbox;
            Canvas c = vb != null ? (vb.Child as Canvas) : (content as Canvas);
            if (c == null) return;
            foreach (UIElement child in c.Children)
            {
                Shape s = child as Shape;
                if (s != null) s.Stroke = brush;
            }
        }

        private static UIElement WrapCanvas(Canvas c, double size)
        {
            Viewbox vb = new Viewbox();
            vb.Width = size;
            vb.Height = size;
            vb.Stretch = Stretch.Uniform;
            vb.Child = c;
            return vb;
        }

        private static Canvas MakeLucideCanvas()
        {
            Canvas c = new Canvas();
            c.Width = 24;
            c.Height = 24;
            return c;
        }

        private static System.Windows.Shapes.Path MakeLucidePath(string data, SolidColorBrush stroke)
        {
            System.Windows.Shapes.Path p = new System.Windows.Shapes.Path();
            p.Data = Geometry.Parse(data);
            p.Stroke = stroke;
            p.StrokeThickness = 2.0;
            p.StrokeStartLineCap = PenLineCap.Round;
            p.StrokeEndLineCap = PenLineCap.Round;
            p.StrokeLineJoin = PenLineJoin.Round;
            return p;
        }

        // User-provided custom Paste SVG (viewBox 0 0 1024 1024)
        private static UIElement BuildCustomPasteIcon(bool dark)
        {
            Canvas c = new Canvas();
            c.Width = 1024;
            c.Height = 1024;

            SolidColorBrush fillLight = dark
                ? FrozenBrush(0xFF, 0x45, 0x47, 0x5A)
                : FrozenBrush(0xFF, 0xCB, 0xCB, 0xCB);

            SolidColorBrush fillOutline = dark
                ? FrozenBrush(0xFF, 0xCD, 0xD6, 0xF4)
                : FrozenBrush(0xFF, 0x7D, 0x7D, 0x7D);

            System.Windows.Shapes.Path p1 = new System.Windows.Shapes.Path();
            p1.Fill = fillLight;
            p1.Data = Geometry.Parse("M796 938.3H128c-4.4 0-8-3.6-8-8v-735c0-4.4 3.6-8 8-8h668c4.4 0 8 3.6 8 8v735c0 4.4-3.6 8-8 8z");
            c.Children.Add(p1);

            System.Windows.Shapes.Path p2 = new System.Windows.Shapes.Path();
            p2.Fill = fillOutline;
            p2.Data = Geometry.Parse("M750.3 961.7H173.7c-42.5 0-77.1-34.6-77.1-77.1V240.9c0-42.5 34.6-77.1 77.1-77.1h576.6c42.5 0 77.1 34.6 77.1 77.1v643.7c0 42.5-34.6 77.1-77.1 77.1zM173.7 210.8c-16.6 0-30.2 13.5-30.2 30.2v643.7c0 16.6 13.5 30.2 30.2 30.2h576.6c16.6 0 30.2-13.5 30.2-30.2V240.9c0-16.6-13.5-30.2-30.2-30.2H173.7z");
            c.Children.Add(p2);

            System.Windows.Shapes.Path p3 = new System.Windows.Shapes.Path();
            p3.Fill = fillOutline;
            p3.Data = Geometry.Parse("M850.9 861.2v-46.9c5.1 0 10-1.2 14.5-3.7l22.6 41.2c-11.4 6.1-24.2 9.4-37.1 9.4zM927.7 790.9l-46.8-4c0.1-0.9 0.1-1.9 0.1-2.8v-47.7h47v47.7c0 2.3-0.1 4.5-0.3 6.8z m0.3-107.2h-46.9v-52.6H928v52.6z m0-105.1h-46.9V526H928v52.6z m0-105.1h-46.9v-52.6H928v52.6z m0-105.1h-46.9v-52.6H928v52.6z m0-105.2h-46.9v-52.6H928v52.6z m0-105.1h-46.9v-17.7c0-6.7-2.1-13-6.1-18.2l37.4-28.4c10.3 13.5 15.7 29.6 15.7 46.6v17.7z m-656.4-47.8l-4-46.8c2.2-0.2 4.4-0.3 6.7-0.3h47.9v46.9h-47.9c-1 0.1-1.9 0.1-2.7 0.2z m576.2-0.1h-52.6V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9z m-105.2 0H585V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9zM244.1 140.4h-46.9c0-12.9 3.3-25.7 9.4-37l41.2 22.5c-2.5 4.5-3.7 9.3-3.7 14.5z");
            c.Children.Add(p3);

            return WrapCanvas(c, 16);
        }

        // Lucide: square-split-horizontal (左右拆分)
        private static UIElement BuildSplitRightIcon(SolidColorBrush stroke)
        {
            Canvas c = MakeLucideCanvas();
            c.Children.Add(MakeLucidePath("M 8,21 L 5,21 A 2,2 0 0 1 3,19 L 3,5 A 2,2 0 0 1 5,3 L 8,3", stroke));
            c.Children.Add(MakeLucidePath("M 16,3 L 19,3 A 2,2 0 0 1 21,5 L 21,19 A 2,2 0 0 1 19,21 L 16,21", stroke));
            c.Children.Add(MakeLucidePath("M 12,2 L 12,22", stroke));
            return WrapCanvas(c, 16);
        }

        // Lucide: square-split-vertical (上下拆分)
        private static UIElement BuildSplitDownIcon(SolidColorBrush stroke)
        {
            Canvas c = MakeLucideCanvas();
            c.Children.Add(MakeLucidePath("M 3,8 L 3,5 A 2,2 0 0 1 5,3 L 19,3 A 2,2 0 0 1 21,5 L 21,8", stroke));
            c.Children.Add(MakeLucidePath("M 21,16 L 21,19 A 2,2 0 0 1 19,21 L 5,21 A 2,2 0 0 1 3,19 L 3,16", stroke));
            c.Children.Add(MakeLucidePath("M 2,12 L 22,12", stroke));
            return WrapCanvas(c, 16);
        }

        // Lucide: x (关闭当前窗格)
        private static UIElement BuildCloseIcon(SolidColorBrush stroke)
        {
            Canvas c = MakeLucideCanvas();
            c.Children.Add(MakeLucidePath("M 18,6 L 6,18", stroke));
            c.Children.Add(MakeLucidePath("M 6,6 L 18,18", stroke));
            return WrapCanvas(c, 16);
        }

        // Lucide: ellipsis (更多 — 三个点)
        private static UIElement BuildMoreIcon(SolidColorBrush fill)
        {
            Canvas c = MakeLucideCanvas();
            double[] xs = new double[] { 5.0, 12.0, 19.0 };
            for (int i = 0; i < xs.Length; i++)
            {
                Ellipse dot = new Ellipse();
                dot.Width = 3.0;
                dot.Height = 3.0;
                dot.Fill = fill;
                Canvas.SetLeft(dot, xs[i] - 1.5);
                Canvas.SetTop(dot, 12.0 - 1.5);
                c.Children.Add(dot);
            }
            return WrapCanvas(c, 16);
        }

        public void ShowAtPhysicalPoint(int physX, int physY)
        {
            SyncTheme();
            _pressedButton = null;

            foreach (Button btn in _buttons)
            {
                if (btn.Template != null)
                {
                    Border b = btn.Template.FindName("Bd", btn) as Border;
                    if (b != null) b.Background = MediaBrushes.Transparent;
                }
            }

            UIElement contentEl = Content as UIElement;
            if (contentEl != null)
            {
                contentEl.Measure(new System.Windows.Size(double.PositiveInfinity, double.PositiveInfinity));
            }
            double dipW = (contentEl != null && contentEl.DesiredSize.Width > 0) ? contentEl.DesiredSize.Width : 230;
            double dipH = (contentEl != null && contentEl.DesiredSize.Height > 0) ? contentEl.DesiredSize.Height : 68;

            double scale = NativeMethods.GetDpiScaleAtPoint(physX, physY);
            _lastScale = scale;

            int physW = (int)Math.Ceiling(dipW * scale);
            int physH = (int)Math.Ceiling(dipH * scale);

            int padLeft = (int)Math.Round(ShadowPadLeft * scale);
            int padTop = (int)Math.Round(ShadowPadTop * scale);
            int padBottom = (int)Math.Round(ShadowPadBottom * scale);
            int cardH = physH - padTop - padBottom;

            int targetX = physX - padLeft - (int)Math.Round(16 * scale);
            int targetY = physY - padTop - cardH - (int)Math.Round(10 * scale);

            NativeMethods.POINT monPt;
            monPt.X = physX;
            monPt.Y = physY;
            IntPtr mon = NativeMethods.MonitorFromPoint(monPt, NativeMethods.MONITOR_DEFAULTTONEAREST);
            if (mon != IntPtr.Zero)
            {
                NativeMethods.MONITORINFO mi = new NativeMethods.MONITORINFO();
                mi.cbSize = (uint)Marshal.SizeOf(typeof(NativeMethods.MONITORINFO));
                if (NativeMethods.GetMonitorInfo(mon, ref mi))
                {
                    if (targetY + padTop < mi.rcWork.Top + 4)
                    {
                        targetY = physY - padTop + (int)Math.Round(12 * scale);
                    }
                    if (targetX + padLeft < mi.rcWork.Left + 4)
                        targetX = mi.rcWork.Left + 4 - padLeft;
                    if (targetX + physW - padLeft > mi.rcWork.Right - 4)
                        targetX = mi.rcWork.Right - 4 - (physW - padLeft);
                    if (targetY + physH - padBottom > mi.rcWork.Bottom - 4)
                        targetY = mi.rcWork.Bottom - 4 - (physH - padBottom);
                }
            }

            Left = targetX / scale;
            Top = targetY / scale;

            Opacity = 0;
            Show();

            IntPtr hwnd = new WindowInteropHelper(this).Handle;
            if (hwnd != IntPtr.Zero)
            {
                NativeMethods.SetWindowPos(
                    hwnd, NativeMethods.HWND_TOPMOST,
                    targetX, targetY, 0, 0,
                    NativeMethods.SWP_NOSIZE | NativeMethods.SWP_NOACTIVATE | NativeMethods.SWP_SHOWWINDOW);
            }

            DoubleAnimation fade = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(85));
            BeginAnimation(OpacityProperty, fade);
        }

        public bool ContainsPhysicalPoint(int physX, int physY)
        {
            if (!IsVisible) return false;
            IntPtr hwnd = new WindowInteropHelper(this).Handle;
            if (hwnd == IntPtr.Zero) return false;
            NativeMethods.RECT r;
            if (!NativeMethods.GetWindowRect(hwnd, out r)) return false;

            int pl = (int)Math.Round(ShadowPadLeft * _lastScale);
            int pt = (int)Math.Round(ShadowPadTop * _lastScale);
            int pr = (int)Math.Round(ShadowPadRight * _lastScale);
            int pb = (int)Math.Round(ShadowPadBottom * _lastScale);

            return physX >= r.Left + pl - 2 && physX <= r.Right - pr + 2 &&
                   physY >= r.Top + pt - 2 && physY <= r.Bottom - pb + 2;
        }

        public void RenderPreviewPng(string outputPath)
        {
            Grid canvas = new Grid();
            canvas.Background = FrozenBrush(0xFF, 0xEF, 0xF1, 0xF5);
            canvas.Width = 340;
            canvas.Height = 120;

            Grid content = Content as Grid;
            Content = null;
            content.HorizontalAlignment = HorizontalAlignment.Center;
            content.VerticalAlignment = VerticalAlignment.Center;
            canvas.Children.Add(content);

            canvas.Measure(new System.Windows.Size(340, 120));
            canvas.Arrange(new Rect(0, 0, 340, 120));
            canvas.UpdateLayout();

            RenderTargetBitmap rtb = new RenderTargetBitmap(680, 240, 192, 192, PixelFormats.Pbgra32);
            rtb.Render(canvas);

            PngBitmapEncoder enc = new PngBitmapEncoder();
            enc.Frames.Add(BitmapFrame.Create(rtb));
            using (FileStream fs = File.Create(outputPath))
            {
                enc.Save(fs);
            }
        }
    }

    internal class SplitterOverlayWindow : Window
    {
        private static readonly SolidColorBrush HitFill = CreateFrozen(1, 0, 0, 0);
        private static readonly SolidColorBrush AccentLight = CreateFrozen(0xFF, 0x1E, 0x66, 0xF5);
        private static readonly SolidColorBrush AccentDark = CreateFrozen(0xFF, 0x89, 0xB4, 0xFA);

        private static SolidColorBrush CreateFrozen(byte a, byte r, byte g, byte b)
        {
            SolidColorBrush br = new SolidColorBrush(MediaColor.FromArgb(a, r, g, b));
            br.Freeze();
            return br;
        }

        public DividerInfo Divider;
        public IntPtr TargetWtHwnd;

        private readonly Border _hitArea;
        private readonly Border _accentBar;

        private bool _isHovered;
        private bool _isDragging;
        private double _dpiScale = 1.0;

        private int _lastX, _lastY, _lastW, _lastH;
        private bool _lastIsVertical;
        private bool _hasLayout;

        public SplitterOverlayWindow()
        {
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = MediaBrushes.Transparent;
            ShowInTaskbar = false;
            ShowActivated = false;
            Topmost = true;
            ResizeMode = ResizeMode.NoResize;
            Focusable = false;

            Grid grid = new Grid();
            _hitArea = new Border();
            _hitArea.Background = HitFill;

            _accentBar = new Border();
            _accentBar.CornerRadius = new CornerRadius(1.5);
            _accentBar.Opacity = 0;
            _accentBar.IsHitTestVisible = false;

            grid.Children.Add(_hitArea);
            grid.Children.Add(_accentBar);
            Content = grid;

            SourceInitialized += delegate { NativeMethods.ApplyNoActivateStyle(this); };

            MouseEnter += delegate { _isHovered = true; UpdateBarVisual(); };
            MouseLeave += delegate { _isHovered = false; UpdateBarVisual(); };
        }

        public void SetDraggingVisual(bool dragging)
        {
            _isDragging = dragging;
            UpdateBarVisual();
        }

        private void UpdateBarVisual()
        {
            if (_isDragging)
                _accentBar.Opacity = 0.95;
            else if (_isHovered)
                _accentBar.Opacity = 0.55;
            else
                _accentBar.Opacity = 0.0;
        }

        public void Configure(IntPtr wtHwnd, DividerInfo divider, bool allowPromoteTopmost)
        {
            TargetWtHwnd = wtHwnd;
            Divider = divider;

            int midX = divider.IsVertical ? divider.Center : (divider.Start + divider.End) / 2;
            int midY = divider.IsVertical ? (divider.Start + divider.End) / 2 : divider.Center;
            _dpiScale = NativeMethods.GetDpiScaleAtPoint(midX, midY);

            int thicknessPhys = Math.Max(8, (int)Math.Round(8 * _dpiScale));
            int cornerTrim = Math.Max(3, (int)Math.Round(3 * _dpiScale));

            int x, y, w, h;
            if (divider.IsVertical)
            {
                x = divider.Center - thicknessPhys / 2;
                y = divider.Start + cornerTrim;
                w = thicknessPhys;
                h = Math.Max(16, (divider.End - divider.Start) - cornerTrim * 2);
            }
            else
            {
                x = divider.Start + cornerTrim;
                y = divider.Center - thicknessPhys / 2;
                w = Math.Max(16, (divider.End - divider.Start) - cornerTrim * 2);
                h = thicknessPhys;
            }

            if (IsVisible && _hasLayout &&
                x == _lastX && y == _lastY && w == _lastW && h == _lastH &&
                divider.IsVertical == _lastIsVertical)
            {
                return;
            }

            _lastX = x; _lastY = y; _lastW = w; _lastH = h;
            _lastIsVertical = divider.IsVertical;
            _hasLayout = true;

            if (divider.IsVertical)
            {
                Cursor = Cursors.SizeWE;
                _accentBar.Width = 2.5;
                _accentBar.Height = double.NaN;
                _accentBar.HorizontalAlignment = HorizontalAlignment.Center;
                _accentBar.VerticalAlignment = VerticalAlignment.Stretch;
                _accentBar.Margin = new Thickness(0, 2, 0, 2);
            }
            else
            {
                Cursor = Cursors.SizeNS;
                _accentBar.Width = double.NaN;
                _accentBar.Height = 2.5;
                _accentBar.HorizontalAlignment = HorizontalAlignment.Stretch;
                _accentBar.VerticalAlignment = VerticalAlignment.Center;
                _accentBar.Margin = new Thickness(2, 0, 2, 0);
            }

            _accentBar.Background = ThemeHelper.IsDarkTheme() ? AccentDark : AccentLight;

            Left = x / _dpiScale;
            Top = y / _dpiScale;
            Width = w / _dpiScale;
            Height = h / _dpiScale;

            if (!IsVisible) Show();

            IntPtr hwnd = new WindowInteropHelper(this).Handle;
            if (hwnd != IntPtr.Zero)
            {
                uint flags = NativeMethods.SWP_NOACTIVATE | NativeMethods.SWP_SHOWWINDOW;
                if (!allowPromoteTopmost) flags |= NativeMethods.SWP_NOZORDER;
                NativeMethods.SetWindowPos(hwnd, NativeMethods.HWND_TOPMOST, x, y, w, h, flags);
            }
        }

        public void MoveToCenter(int centerPhys)
        {
            IntPtr hwnd = new WindowInteropHelper(this).Handle;
            if (hwnd == IntPtr.Zero || Divider == null) return;

            NativeMethods.RECT cur;
            if (!NativeMethods.GetWindowRect(hwnd, out cur)) return;

            int newX = Divider.IsVertical ? (centerPhys - cur.Width / 2) : cur.Left;
            int newY = Divider.IsVertical ? cur.Top : (centerPhys - cur.Height / 2);

            _lastX = newX;
            _lastY = newY;
            NativeMethods.SetWindowPos(
                hwnd, NativeMethods.HWND_TOPMOST,
                newX, newY, 0, 0,
                NativeMethods.SWP_NOSIZE | NativeMethods.SWP_NOACTIVATE);
        }

        public bool ContainsPhysicalPoint(int physX, int physY)
        {
            if (!IsVisible) return false;
            IntPtr hwnd = new WindowInteropHelper(this).Handle;
            if (hwnd == IntPtr.Zero) return false;
            NativeMethods.RECT r;
            if (!NativeMethods.GetWindowRect(hwnd, out r)) return false;
            return r.Contains(physX, physY);
        }

        public void ResetLayoutCache()
        {
            _hasLayout = false;
            _isHovered = false;
            _isDragging = false;
            UpdateBarVisual();
        }
    }

    internal class DragSession
    {
        public SplitterOverlayWindow Sash;
        public DividerInfo Divider;
        public IntPtr WtHwnd;
        public PaneInfo ActivePane;
        public PaneInfo AltPane;
        public bool TriedAltPane;
        public double LastDivPos;
        public double StepPx; // WT resizes in 5% increments of split span
        public int StuckDirection;
        public int LastDispatchTick;
    }

    internal class LiteRightCController : IDisposable
    {
        private const string RunRegistryPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
        private const string RunValueName = "LiteRightC";

        private readonly Dispatcher _dispatcher;
        private readonly FloatingMenuWindow _menu;
        private readonly List<SplitterOverlayWindow> _sashes = new List<SplitterOverlayWindow>();

        private IntPtr _mouseHook;
        private IntPtr _keyHook;
        private NativeMethods.HookProc _mouseHookProc;
        private NativeMethods.HookProc _keyHookProc;

        private IntPtr _fgWinEventHook;
        private IntPtr _locWinEventHook;
        private NativeMethods.WinEventDelegate _winEventProc;

        private readonly DispatcherTimer _syncTimer;
        private readonly DispatcherTimer _debounceTimer;
        private readonly DispatcherTimer _dragTimer;

        private Forms.NotifyIcon _trayIcon;
        private IntPtr _trayIconHandle;
        private Forms.ToolStripMenuItem _enabledMenuItem;
        private Forms.ToolStripMenuItem _startupMenuItem;

        private volatile bool _enabled = true;
        private volatile bool _menuVisible = false;
        private volatile bool _isDraggingSash = false;

        private bool _swallowingRightClick = false;
        private NativeMethods.POINT _rightDownPt;
        private IntPtr _rightDownWtHwnd = IntPtr.Zero;

        private IntPtr _activeWtHwnd = IntPtr.Zero;
        private TerminalSnapshot _cachedSnapshot = new TerminalSnapshot();
        private IntPtr _menuTargetWtHwnd = IntPtr.Zero;
        private PaneInfo _menuTargetPane = null;
        private DragSession _dragSession = null;

        public LiteRightCController(Dispatcher dispatcher)
        {
            _dispatcher = dispatcher;
            _menu = new FloatingMenuWindow();
            _menu.ActionSelected += OnMenuActionSelected;

            _dragTimer = new DispatcherTimer(DispatcherPriority.Input);
            _dragTimer.Interval = TimeSpan.FromMilliseconds(20);
            _dragTimer.Tick += OnDragTick;

            _debounceTimer = new DispatcherTimer(DispatcherPriority.Background);
            _debounceTimer.Interval = TimeSpan.FromMilliseconds(90);
            _debounceTimer.Tick += delegate
            {
                _debounceTimer.Stop();
                RefreshActiveTerminalLayout();
            };

            SetupTrayIcon();
            InstallHooks();

            // Gentle fallback sync (only when WT is foreground, zero COM leaks via UIA3)
            _syncTimer = new DispatcherTimer(DispatcherPriority.Background);
            _syncTimer.Interval = TimeSpan.FromMilliseconds(1000);
            _syncTimer.Tick += delegate { RefreshActiveTerminalLayout(); };
            _syncTimer.Start();

            RefreshActiveTerminalLayout();
        }

        private void SetupTrayIcon()
        {
            _trayIcon = new Forms.NotifyIcon();
            _trayIcon.Icon = CreateTrayIcon(out _trayIconHandle);
            _trayIcon.Text = "LiteRightC - Windows Terminal 快捷右键 & 分屏调节";
            _trayIcon.Visible = true;

            Forms.ContextMenuStrip cms = new Forms.ContextMenuStrip();

            Forms.ToolStripMenuItem title = new Forms.ToolStripMenuItem("LiteRightC");
            title.Enabled = false;
            cms.Items.Add(title);
            cms.Items.Add(new Forms.ToolStripSeparator());

            _enabledMenuItem = new Forms.ToolStripMenuItem("启用右键菜单与分屏拖拽");
            _enabledMenuItem.Checked = true;
            _enabledMenuItem.CheckOnClick = true;
            _enabledMenuItem.Click += delegate
            {
                _enabled = _enabledMenuItem.Checked;
                if (!_enabled)
                {
                    EndDragSession();
                    HideMenu();
                    HideAllSashes();
                }
                else
                {
                    RefreshActiveTerminalLayout();
                }
            };
            cms.Items.Add(_enabledMenuItem);

            _startupMenuItem = new Forms.ToolStripMenuItem("开机自动启动");
            _startupMenuItem.Checked = IsStartupEnabled();
            _startupMenuItem.CheckOnClick = true;
            _startupMenuItem.Click += delegate
            {
                SetStartupEnabled(_startupMenuItem.Checked);
            };
            cms.Items.Add(_startupMenuItem);

            cms.Items.Add(new Forms.ToolStripSeparator());

            Forms.ToolStripMenuItem openDirItem = new Forms.ToolStripMenuItem("打开程序目录");
            openDirItem.Click += delegate
            {
                try
                {
                    string dir = System.IO.Path.GetDirectoryName(Process.GetCurrentProcess().MainModule.FileName);
                    if (!string.IsNullOrEmpty(dir)) Process.Start("explorer.exe", dir);
                }
                catch { }
            };
            cms.Items.Add(openDirItem);

            Forms.ToolStripMenuItem exitItem = new Forms.ToolStripMenuItem("退出");
            exitItem.Click += delegate
            {
                Application.Current.Shutdown();
            };
            cms.Items.Add(exitItem);

            _trayIcon.ContextMenuStrip = cms;
        }

        private static Icon CreateTrayIcon(out IntPtr hIcon)
        {
            using (Bitmap bmp = new Bitmap(32, 32))
            using (Graphics g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(System.Drawing.Color.Transparent);

                using (SolidBrush bg = new SolidBrush(System.Drawing.Color.FromArgb(0x1E, 0x66, 0xF5)))
                using (GraphicsPath path = RoundedRectPath(2, 4, 28, 24, 6))
                {
                    g.FillPath(bg, path);
                }

                using (System.Drawing.Pen pen = new System.Drawing.Pen(System.Drawing.Color.White, 2.2f))
                {
                    pen.StartCap = LineCap.Round;
                    pen.EndCap = LineCap.Round;
                    g.DrawLine(pen, 16, 7, 16, 25);
                    g.DrawLine(pen, 7, 12, 11, 16);
                    g.DrawLine(pen, 11, 16, 7, 20);
                    g.DrawLine(pen, 19, 16, 26, 16);
                }

                hIcon = bmp.GetHicon();
                return Icon.FromHandle(hIcon);
            }
        }

        private static GraphicsPath RoundedRectPath(float x, float y, float w, float h, float r)
        {
            GraphicsPath gp = new GraphicsPath();
            float d = r * 2;
            gp.AddArc(x, y, d, d, 180, 90);
            gp.AddArc(x + w - d, y, d, d, 270, 90);
            gp.AddArc(x + w - d, y + h - d, d, d, 0, 90);
            gp.AddArc(x, y + h - d, d, d, 90, 90);
            gp.CloseFigure();
            return gp;
        }

        private static bool IsStartupEnabled()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(RunRegistryPath, false))
                {
                    if (key == null) return false;
                    object val = key.GetValue(RunValueName);
                    return val != null && !string.IsNullOrEmpty(val.ToString());
                }
            }
            catch { return false; }
        }

        private static void SetStartupEnabled(bool enable)
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(RunRegistryPath, true))
                {
                    if (key == null) return;
                    if (enable)
                    {
                        string exe = Process.GetCurrentProcess().MainModule.FileName;
                        key.SetValue(RunValueName, "\"" + exe + "\"");
                    }
                    else
                    {
                        key.DeleteValue(RunValueName, false);
                    }
                }
            }
            catch { }
        }

        private void InstallHooks()
        {
            _mouseHookProc = MouseHookCallback;
            _keyHookProc = KeyboardHookCallback;

            IntPtr hMod = NativeMethods.GetModuleHandle(null);
            _mouseHook = NativeMethods.SetWindowsHookEx(NativeMethods.WH_MOUSE_LL, _mouseHookProc, hMod, 0);
            _keyHook = NativeMethods.SetWindowsHookEx(NativeMethods.WH_KEYBOARD_LL, _keyHookProc, hMod, 0);

            _winEventProc = WinEventCallback;
            _fgWinEventHook = NativeMethods.SetWinEventHook(
                NativeMethods.EVENT_SYSTEM_FOREGROUND,
                NativeMethods.EVENT_SYSTEM_MINIMIZEEND,
                IntPtr.Zero, _winEventProc, 0, 0,
                NativeMethods.WINEVENT_OUTOFCONTEXT | NativeMethods.WINEVENT_SKIPOWNPROCESS);

            _locWinEventHook = NativeMethods.SetWinEventHook(
                NativeMethods.EVENT_OBJECT_LOCATIONCHANGE,
                NativeMethods.EVENT_OBJECT_LOCATIONCHANGE,
                IntPtr.Zero, _winEventProc, 0, 0,
                NativeMethods.WINEVENT_OUTOFCONTEXT | NativeMethods.WINEVENT_SKIPOWNPROCESS);
        }

        private void WinEventCallback(
            IntPtr hWinEventHook, uint eventType, IntPtr hwnd,
            int idObject, int idChild, uint dwEventThread, uint dwmsEventTime)
        {
            if (!_enabled) return;

            if (eventType == NativeMethods.EVENT_OBJECT_LOCATIONCHANGE)
            {
                if (idObject != 0 || hwnd == IntPtr.Zero || hwnd != _activeWtHwnd) return;
                QueueDebouncedRefresh();
                return;
            }

            if (eventType == NativeMethods.EVENT_SYSTEM_FOREGROUND ||
                eventType == NativeMethods.EVENT_SYSTEM_MINIMIZESTART ||
                eventType == NativeMethods.EVENT_SYSTEM_MINIMIZEEND)
            {
                _dispatcher.BeginInvoke(DispatcherPriority.Normal, new Action(RefreshActiveTerminalLayout));
            }
        }

        private void QueueDebouncedRefresh()
        {
            if (!_debounceTimer.IsEnabled)
                _debounceTimer.Start();
        }

        private IntPtr KeyboardHookCallback(int nCode, IntPtr wParam, IntPtr lParam)
        {
            if (nCode >= 0 && (_menuVisible || _isDraggingSash))
            {
                int msg = wParam.ToInt32();
                if (msg == NativeMethods.WM_KEYDOWN || msg == NativeMethods.WM_SYSKEYDOWN)
                {
                    NativeMethods.KBDLLHOOKSTRUCT kb =
                        (NativeMethods.KBDLLHOOKSTRUCT)Marshal.PtrToStructure(lParam, typeof(NativeMethods.KBDLLHOOKSTRUCT));
                    if (kb.vkCode == NativeMethods.VK_ESCAPE)
                    {
                        if (_menuVisible) _dispatcher.BeginInvoke(new Action(HideMenu));
                        if (_isDraggingSash) _dispatcher.BeginInvoke(new Action(EndDragSession));
                        return (IntPtr)1;
                    }
                }
            }
            return NativeMethods.CallNextHookEx(_keyHook, nCode, wParam, lParam);
        }

        private SplitterOverlayWindow FindSashAtPoint(int physX, int physY)
        {
            for (int i = 0; i < _sashes.Count; i++)
            {
                if (_sashes[i].ContainsPhysicalPoint(physX, physY))
                    return _sashes[i];
            }
            return null;
        }

        private IntPtr MouseHookCallback(int nCode, IntPtr wParam, IntPtr lParam)
        {
            if (nCode >= 0 && _enabled)
            {
                int msg = wParam.ToInt32();
                if (msg == NativeMethods.WM_LBUTTONDOWN ||
                    msg == NativeMethods.WM_LBUTTONUP ||
                    msg == NativeMethods.WM_MBUTTONDOWN ||
                    msg == NativeMethods.WM_RBUTTONDOWN ||
                    msg == NativeMethods.WM_RBUTTONUP)
                {
                    NativeMethods.MSLLHOOKSTRUCT hs =
                        (NativeMethods.MSLLHOOKSTRUCT)Marshal.PtrToStructure(lParam, typeof(NativeMethods.MSLLHOOKSTRUCT));

                    if ((hs.flags & NativeMethods.LLMHF_INJECTED) != 0)
                    {
                        return NativeMethods.CallNextHookEx(_mouseHook, nCode, wParam, lParam);
                    }

                    NativeMethods.POINT pt = hs.pt;

                    if (_isDraggingSash)
                    {
                        if (msg == NativeMethods.WM_LBUTTONUP)
                        {
                            _isDraggingSash = false;
                            _dispatcher.BeginInvoke(new Action(EndDragSession));
                            return (IntPtr)1;
                        }
                        return NativeMethods.CallNextHookEx(_mouseHook, nCode, wParam, lParam);
                    }

                    if (_menuVisible)
                    {
                        bool insideMenu = _menu.ContainsPhysicalPoint(pt.X, pt.Y);
                        if (insideMenu)
                        {
                            if (msg == NativeMethods.WM_RBUTTONDOWN || msg == NativeMethods.WM_RBUTTONUP)
                                return (IntPtr)1;
                            return NativeMethods.CallNextHookEx(_mouseHook, nCode, wParam, lParam);
                        }
                        if (msg == NativeMethods.WM_LBUTTONDOWN || msg == NativeMethods.WM_MBUTTONDOWN)
                        {
                            _dispatcher.BeginInvoke(new Action(HideMenu));
                        }
                    }

                    if (msg == NativeMethods.WM_LBUTTONDOWN)
                    {
                        SplitterOverlayWindow hitSash = FindSashAtPoint(pt.X, pt.Y);
                        if (hitSash != null && hitSash.Divider != null)
                        {
                            _isDraggingSash = true;
                            SplitterOverlayWindow captured = hitSash;
                            _dispatcher.BeginInvoke(new Action(delegate
                            {
                                BeginDragSession(captured);
                            }));
                            return (IntPtr)1;
                        }
                    }

                    if (msg == NativeMethods.WM_RBUTTONDOWN)
                    {
                        if (!NativeMethods.IsShiftHeld())
                        {
                            IntPtr wtHwnd;
                            if (IsPointInTerminalContent(pt, out wtHwnd))
                            {
                                _swallowingRightClick = true;
                                _rightDownPt = pt;
                                _rightDownWtHwnd = wtHwnd;
                                return (IntPtr)1;
                            }
                        }
                        if (_menuVisible)
                        {
                            _dispatcher.BeginInvoke(new Action(HideMenu));
                        }
                    }
                    else if (msg == NativeMethods.WM_RBUTTONUP)
                    {
                        if (_swallowingRightClick)
                        {
                            _swallowingRightClick = false;
                            IntPtr targetWt = _rightDownWtHwnd;
                            int dx = Math.Abs(pt.X - _rightDownPt.X);
                            int dy = Math.Abs(pt.Y - _rightDownPt.Y);

                            if (dx <= 14 && dy <= 14 && targetWt != IntPtr.Zero)
                            {
                                NativeMethods.POINT clickPt = pt;
                                _dispatcher.BeginInvoke(new Action(delegate
                                {
                                    OpenMenuAt(targetWt, clickPt);
                                }));
                            }
                            return (IntPtr)1;
                        }
                    }
                }
            }

            return NativeMethods.CallNextHookEx(_mouseHook, nCode, wParam, lParam);
        }

        private void BeginDragSession(SplitterOverlayWindow sash)
        {
            if (sash == null || sash.Divider == null || sash.TargetWtHwnd == IntPtr.Zero)
            {
                _isDraggingSash = false;
                return;
            }

            HideMenu();

            DividerInfo d = sash.Divider;
            DragSession sess = new DragSession();
            sess.Sash = sash;
            sess.Divider = d;
            sess.WtHwnd = sash.TargetWtHwnd;
            sess.LastDivPos = d.Center;
            // Windows Terminal resizes in 5% increments of the split container span
            sess.StepPx = Math.Max(18.0, d.SpanSize * 0.05);
            sess.StuckDirection = 0;
            sess.LastDispatchTick = 0;

            if (!d.FirstHasOuterNeighbor)
            {
                sess.ActivePane = d.FirstPane;
                sess.AltPane = d.SecondPane;
            }
            else if (!d.SecondHasOuterNeighbor)
            {
                sess.ActivePane = d.SecondPane;
                sess.AltPane = d.FirstPane;
            }
            else
            {
                sess.ActivePane = d.FirstPane;
                sess.AltPane = d.SecondPane;
            }

            _dragSession = sess;
            sash.SetDraggingVisual(true);

            for (int i = 0; i < _sashes.Count; i++)
            {
                if (_sashes[i] != sash && _sashes[i].IsVisible)
                    _sashes[i].Hide();
            }

            if (NativeMethods.GetForegroundWindow() != sess.WtHwnd)
            {
                NativeMethods.SetForegroundWindow(sess.WtHwnd);
            }
            PaneInspector.EnsurePaneFocused(sess.WtHwnd, sess.ActivePane);

            _dragTimer.Start();
        }

        private void OnDragTick(object sender, EventArgs e)
        {
            DragSession sess = _dragSession;
            if (sess == null || !_isDraggingSash)
            {
                _dragTimer.Stop();
                return;
            }

            if ((NativeMethods.GetAsyncKeyState(NativeMethods.VK_LBUTTON) & 0x8000) == 0)
            {
                EndDragSession();
                return;
            }

            int now = Environment.TickCount;
            if (sess.LastDispatchTick != 0 && unchecked(now - sess.LastDispatchTick) < 35)
                return;

            NativeMethods.POINT pt;
            if (!NativeMethods.GetCursorPos(out pt)) return;

            DividerInfo d = sess.Divider;
            double cursorCoord = d.IsVertical ? pt.X : pt.Y;
            double delta = cursorCoord - sess.LastDivPos;
            int dir = delta > 0 ? 1 : (delta < 0 ? -1 : 0);
            if (dir == 0) return;

            if (sess.StuckDirection != 0)
            {
                if (dir == sess.StuckDirection) return;
                sess.StuckDirection = 0;
            }

            // Trigger 1 step once cursor crosses 55% of one 5%-grid increment -> zero oscillation
            double threshold = Math.Max(10.0, sess.StepPx * 0.55);
            if (Math.Abs(delta) < threshold) return;

            sess.LastDispatchTick = now;

            ushort vk;
            if (d.IsVertical)
                vk = (dir > 0) ? NativeMethods.VK_F20 : NativeMethods.VK_F19;
            else
                vk = (dir > 0) ? NativeMethods.VK_F22 : NativeMethods.VK_F21;

            NativeMethods.SendVirtualKey(vk);

            // Re-inspect divider center cleanly via UIA3
            TerminalSnapshot updated = PaneInspector.Inspect(sess.WtHwnd);
            DividerInfo matched = FindMatchingDivider(updated, d, (int)Math.Round(sess.LastDivPos));
            if (matched != null)
            {
                double moved = Math.Abs(matched.Center - sess.LastDivPos);
                if (moved >= 2.0)
                {
                    if (moved >= 10.0 && moved <= 180.0)
                    {
                        sess.StepPx = (sess.StepPx * 0.4) + (moved * 0.6);
                    }
                    sess.LastDivPos = matched.Center;
                    d.Center = matched.Center;
                    d.FirstPane = matched.FirstPane;
                    d.SecondPane = matched.SecondPane;
                    sess.Sash.MoveToCenter(matched.Center);
                    _cachedSnapshot = updated;
                }
                else
                {
                    if (!sess.TriedAltPane && sess.AltPane != null)
                    {
                        sess.TriedAltPane = true;
                        PaneInfo tmp = sess.ActivePane;
                        sess.ActivePane = sess.AltPane;
                        sess.AltPane = tmp;
                        PaneInspector.EnsurePaneFocused(sess.WtHwnd, sess.ActivePane);
                    }
                    else
                    {
                        sess.StuckDirection = dir;
                    }
                }
            }
        }

        private static DividerInfo FindMatchingDivider(TerminalSnapshot snap, DividerInfo prev, int prevCenter)
        {
            if (snap == null || snap.Dividers.Count == 0) return null;

            DividerInfo best = null;
            int bestDist = int.MaxValue;
            int prevMidSpan = (prev.Start + prev.End) / 2;

            for (int i = 0; i < snap.Dividers.Count; i++)
            {
                DividerInfo cand = snap.Dividers[i];
                if (cand.IsVertical != prev.IsVertical) continue;
                if (prevMidSpan < cand.Start - 10 || prevMidSpan > cand.End + 10) continue;

                int dist = Math.Abs(cand.Center - prevCenter);
                if (dist < bestDist)
                {
                    bestDist = dist;
                    best = cand;
                }
            }
            return best;
        }

        private void EndDragSession()
        {
            _dragTimer.Stop();
            _isDraggingSash = false;
            if (_dragSession != null)
            {
                if (_dragSession.Sash != null)
                    _dragSession.Sash.SetDraggingVisual(false);
                _dragSession = null;
            }
            ScheduleDelayedRefresh(45);
            ScheduleDelayedRefresh(180);
        }

        private bool IsPointInTerminalContent(NativeMethods.POINT pt, out IntPtr wtHwnd)
        {
            wtHwnd = IntPtr.Zero;
            IntPtr wnd = NativeMethods.WindowFromPoint(pt);
            if (wnd == IntPtr.Zero) return false;

            IntPtr root = NativeMethods.GetAncestor(wnd, NativeMethods.GA_ROOT);
            if (!NativeMethods.IsWindowsTerminal(root)) return false;

            TerminalSnapshot snap = _cachedSnapshot;
            if (snap != null && snap.Hwnd == root && snap.Panes.Count > 0)
            {
                for (int i = 0; i < snap.Panes.Count; i++)
                {
                    if (snap.Panes[i].Rect.Contains(pt.X, pt.Y))
                    {
                        wtHwnd = root;
                        return true;
                    }
                }
                return false;
            }

            NativeMethods.RECT r;
            if (NativeMethods.GetWindowRect(root, out r))
            {
                double scale = NativeMethods.GetDpiScaleAtPoint(pt.X, pt.Y);
                int topExclusion = (int)Math.Round(42 * scale);
                if (pt.Y > r.Top + topExclusion && pt.X > r.Left + 4 && pt.X < r.Right - 4 && pt.Y < r.Bottom - 4)
                {
                    wtHwnd = root;
                    return true;
                }
            }
            return false;
        }

        private void OpenMenuAt(IntPtr wtHwnd, NativeMethods.POINT pt)
        {
            if (!_enabled || wtHwnd == IntPtr.Zero) return;

            if (NativeMethods.GetForegroundWindow() != wtHwnd)
            {
                NativeMethods.SetForegroundWindow(wtHwnd);
            }

            TerminalSnapshot snap = PaneInspector.Inspect(wtHwnd);
            _cachedSnapshot = snap;
            _activeWtHwnd = wtHwnd;

            PaneInfo clickedPane = null;
            for (int i = 0; i < snap.Panes.Count; i++)
            {
                if (snap.Panes[i].Rect.Contains(pt.X, pt.Y))
                {
                    clickedPane = snap.Panes[i];
                    break;
                }
            }

            if (clickedPane == null)
            {
                HideMenu();
                return;
            }

            _menuTargetWtHwnd = wtHwnd;
            _menuTargetPane = clickedPane;

            PaneInspector.EnsurePaneFocused(wtHwnd, clickedPane);

            SyncSashes(snap);

            _menuVisible = true;
            _menu.ShowAtPhysicalPoint(pt.X, pt.Y);
        }

        private void HideMenu()
        {
            if (!_menuVisible && !_menu.IsVisible) return;
            _menuVisible = false;
            _menu.Hide();
        }

        private void OnMenuActionSelected(QuickAction action)
        {
            IntPtr wtHwnd = _menuTargetWtHwnd;
            PaneInfo targetPane = _menuTargetPane;
            HideMenu();

            if (wtHwnd == IntPtr.Zero) return;

            if (NativeMethods.GetForegroundWindow() != wtHwnd)
            {
                NativeMethods.SetForegroundWindow(wtHwnd);
            }

            PaneInspector.EnsurePaneFocused(wtHwnd, targetPane);

            ushort vk;
            switch (action)
            {
                case QuickAction.Paste:
                    vk = NativeMethods.VK_F13;
                    break;
                case QuickAction.SplitRight:
                    vk = NativeMethods.VK_F14;
                    break;
                case QuickAction.SplitDown:
                    vk = NativeMethods.VK_F15;
                    break;
                case QuickAction.ClosePane:
                    vk = NativeMethods.VK_F18;
                    break;
                case QuickAction.MoreMenu:
                    // Reserved for user's future custom actions
                    return;
                default:
                    return;
            }

            NativeMethods.SendVirtualKey(vk);

            if (action == QuickAction.SplitRight || action == QuickAction.SplitDown || action == QuickAction.ClosePane)
            {
                ScheduleDelayedRefresh(90);
                ScheduleDelayedRefresh(260);
                ScheduleDelayedRefresh(600);
            }
        }

        private void ScheduleDelayedRefresh(int delayMs)
        {
            DispatcherTimer t = new DispatcherTimer();
            t.Interval = TimeSpan.FromMilliseconds(delayMs);
            t.Tick += delegate
            {
                t.Stop();
                RefreshActiveTerminalLayout();
            };
            t.Start();
        }

        private bool IsOwnWindow(IntPtr hwnd)
        {
            if (hwnd == IntPtr.Zero) return false;
            uint pid;
            NativeMethods.GetWindowThreadProcessId(hwnd, out pid);
            return pid == (uint)Process.GetCurrentProcess().Id;
        }

        private void RefreshActiveTerminalLayout()
        {
            if (!_enabled || _isDraggingSash) return;

            IntPtr fg = NativeMethods.GetForegroundWindow();
            if (IsOwnWindow(fg)) return;

            if (!NativeMethods.IsWindowsTerminal(fg) || NativeMethods.IsIconic(fg))
            {
                _activeWtHwnd = IntPtr.Zero;
                HideMenu();
                HideAllSashes();
                return;
            }

            _activeWtHwnd = fg;
            TerminalSnapshot snap = PaneInspector.Inspect(fg);
            _cachedSnapshot = snap;
            SyncSashes(snap);
        }

        private void SyncSashes(TerminalSnapshot snap)
        {
            if (snap == null || snap.Dividers.Count == 0)
            {
                HideAllSashes();
                return;
            }

            while (_sashes.Count < snap.Dividers.Count)
            {
                _sashes.Add(new SplitterOverlayWindow());
            }

            bool allowPromote = !_menuVisible;
            for (int i = 0; i < snap.Dividers.Count; i++)
            {
                _sashes[i].Configure(snap.Hwnd, snap.Dividers[i], allowPromote);
            }

            for (int i = snap.Dividers.Count; i < _sashes.Count; i++)
            {
                if (_sashes[i].IsVisible)
                {
                    _sashes[i].Hide();
                    _sashes[i].ResetLayoutCache();
                }
            }
        }

        private void HideAllSashes()
        {
            for (int i = 0; i < _sashes.Count; i++)
            {
                if (_sashes[i].IsVisible)
                {
                    _sashes[i].Hide();
                    _sashes[i].ResetLayoutCache();
                }
            }
        }

        public void Dispose()
        {
            if (_syncTimer != null) _syncTimer.Stop();
            if (_debounceTimer != null) _debounceTimer.Stop();
            if (_dragTimer != null) _dragTimer.Stop();

            if (_mouseHook != IntPtr.Zero)
            {
                NativeMethods.UnhookWindowsHookEx(_mouseHook);
                _mouseHook = IntPtr.Zero;
            }
            if (_keyHook != IntPtr.Zero)
            {
                NativeMethods.UnhookWindowsHookEx(_keyHook);
                _keyHook = IntPtr.Zero;
            }
            if (_fgWinEventHook != IntPtr.Zero)
            {
                NativeMethods.UnhookWinEvent(_fgWinEventHook);
                _fgWinEventHook = IntPtr.Zero;
            }
            if (_locWinEventHook != IntPtr.Zero)
            {
                NativeMethods.UnhookWinEvent(_locWinEventHook);
                _locWinEventHook = IntPtr.Zero;
            }

            HideMenu();
            HideAllSashes();

            for (int i = 0; i < _sashes.Count; i++)
            {
                try { _sashes[i].Close(); } catch { }
            }
            try { _menu.Close(); } catch { }

            Uia3.Dispose();

            if (_trayIcon != null)
            {
                _trayIcon.Visible = false;
                _trayIcon.Dispose();
                _trayIcon = null;
            }
            if (_trayIconHandle != IntPtr.Zero)
            {
                NativeMethods.DestroyIcon(_trayIconHandle);
                _trayIconHandle = IntPtr.Zero;
            }
        }
    }

    public static class Program
    {
        private static Mutex _singleInstanceMutex;

        [STAThread]
        public static void Main(string[] args)
        {
            if (args != null && args.Length >= 2 && string.Equals(args[0], "--render-preview", StringComparison.OrdinalIgnoreCase))
            {
                Application previewApp = new Application();
                previewApp.ShutdownMode = ShutdownMode.OnExplicitShutdown;
                previewApp.Startup += delegate
                {
                    FloatingMenuWindow w = new FloatingMenuWindow();
                    w.RenderPreviewPng(args[1]);
                    previewApp.Shutdown();
                };
                previewApp.Run();
                return;
            }

            bool createdNew;
            _singleInstanceMutex = new Mutex(true, @"Global\LiteRightC_SingleInstance_v1", out createdNew);
            if (!createdNew)
            {
                return;
            }

            try
            {
                NativeMethods.SetProcessDpiAwarenessContext(NativeMethods.DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            }
            catch { }

            // Avoid D3D9 GPU swapchain overhead (~140MB) for tiny transparent overlay windows
            RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly;

            Application app = new Application();
            app.ShutdownMode = ShutdownMode.OnExplicitShutdown;

            LiteRightCController controller = null;
            app.Startup += delegate
            {
                controller = new LiteRightCController(app.Dispatcher);
            };
            app.Exit += delegate
            {
                if (controller != null) controller.Dispose();
                if (_singleInstanceMutex != null)
                {
                    try { _singleInstanceMutex.ReleaseMutex(); } catch { }
                    _singleInstanceMutex.Dispose();
                }
            };

            app.Run();
        }
    }
}

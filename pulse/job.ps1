# Windows ends everything in a job when its last holder is gone, however we end.
Add-Type -Namespace Pulse -Name Job -MemberDefinition @'
[DllImport("kernel32.dll")] static extern IntPtr CreateJobObject(IntPtr security, string name);
[DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr job, int kind, byte[] info, int size);
[DllImport("kernel32.dll")] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
public static bool Tie(IntPtr process) {
    byte[] limits = new byte[IntPtr.Size == 8 ? 144 : 112];
    BitConverter.GetBytes(0x2000).CopyTo(limits, 16);
    IntPtr job = CreateJobObject(IntPtr.Zero, null);
    return SetInformationJobObject(job, 9, limits, limits.Length) && AssignProcessToJobObject(job, process);
}
'@

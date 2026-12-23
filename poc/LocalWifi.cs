// Proof of concept: a local-only WPA2 access point on Windows (Wi-Fi Direct "legacy" mode).
// It does not configure NAT or internet sharing. Admin rights are not requested.
// Usage: LocalWifi.exe [--ssid NAME] [--pass PASSPHRASE] [--seconds N]
using System;
using System.Collections.Generic;
using System.IO;
using System.Security.Cryptography;
using System.Threading;
using Windows.Devices.Enumeration;
using Windows.Devices.WiFiDirect;
using Windows.Foundation;
using Windows.Security.Credentials;

static class LocalWifi
{
    // A device object must stay referenced, or Windows drops the client.
    static readonly Dictionary<string, WiFiDirectDevice> clients = new Dictionary<string, WiFiDirectDevice>();
    static readonly ManualResetEvent stop = new ManualResetEvent(false);
    static int exitCode = 0;

    static void Log(string s) { Console.WriteLine("{0:HH:mm:ss} {1}", DateTime.Now, s); }

    static string Arg(string[] a, string name)
    {
        int i = Array.IndexOf(a, name);
        return i >= 0 && i + 1 < a.Length ? a[i + 1] : null;
    }

    // Keep the passphrase between runs so that the phone can remember the network.
    static string SavedPassphrase()
    {
        string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "local-wifi");
        string path = Path.Combine(dir, "passphrase.txt");
        if (File.Exists(path)) return File.ReadAllText(path).Trim();
        const string chars = "abcdefghjkmnpqrstuvwxyz23456789"; // 31 characters, no look-alikes
        var sb = new System.Text.StringBuilder();
        var b = new byte[1];
        using (var rng = RandomNumberGenerator.Create())
            while (sb.Length < 12) { rng.GetBytes(b); if (b[0] < 248) sb.Append(chars[b[0] % 31]); }
        Directory.CreateDirectory(dir);
        File.WriteAllText(path, sb.ToString());
        return sb.ToString();
    }

    // The compiler in Windows cannot await WinRT operations, thus this uses a callback.
    static void Accept(WiFiDirectConnectionRequest request)
    {
        string id = request.DeviceInformation.Id;
        WiFiDirectDevice.FromIdAsync(id).Completed = (op, status) => Accepted(request, id, op);
    }

    static void Accepted(WiFiDirectConnectionRequest request, string id, IAsyncOperation<WiFiDirectDevice> op)
    {
        try
        {
            var dev = op.GetResults(); // throws if the operation failed
            if (dev == null) { Log("Client connection failed"); return; }
            lock (clients) clients[id] = dev;
            dev.ConnectionStatusChanged += (d, _) =>
            {
                Log("Client " + d.ConnectionStatus);
                if (d.ConnectionStatus == WiFiDirectConnectionStatus.Disconnected)
                    lock (clients) clients.Remove(id);
            };
            foreach (var p in dev.GetConnectionEndpointPairs())
                Log("Client connected. Laptop " + p.LocalHostName + ", phone " + p.RemoteHostName);
        }
        catch (Exception e) { Log("Client error: " + e.Message); }
        finally { request.Dispose(); }
    }

    static int Main(string[] args)
    {
        string ssid = Arg(args, "--ssid") ?? "local-wifi-debug";
        string pass = Arg(args, "--pass") ?? SavedPassphrase();
        string secs = Arg(args, "--seconds");

        var listener = new WiFiDirectConnectionListener();
        listener.ConnectionRequested += (s, e) => Accept(e.GetConnectionRequest());

        var publisher = new WiFiDirectAdvertisementPublisher();
        var adv = publisher.Advertisement;
        adv.IsAutonomousGroupOwnerEnabled = true; // be the access point immediately
        adv.LegacySettings.IsEnabled = true;      // let usual Wi-Fi clients join
        adv.LegacySettings.Ssid = ssid;
        adv.LegacySettings.Passphrase = new PasswordCredential { Password = pass };

        publisher.StatusChanged += (s, e) =>
        {
            Log("Access point: " + e.Status + " (error: " + e.Error + ")");
            if (e.Status == WiFiDirectAdvertisementPublisherStatus.Aborted) { exitCode = 1; stop.Set(); }
        };
        Console.CancelKeyPress += (s, e) => { e.Cancel = true; stop.Set(); };

        Console.WriteLine("SSID: " + ssid + "\nPassphrase: " + pass + "\nPress Ctrl+C to stop.");
        publisher.Start();
        stop.WaitOne(secs == null ? Timeout.Infinite : int.Parse(secs) * 1000);
        publisher.Stop();
        lock (clients) { foreach (var c in new List<WiFiDirectDevice>(clients.Values)) c.Dispose(); clients.Clear(); }
        Thread.Sleep(500);
        GC.KeepAlive(listener);
        return exitCode;
    }
}

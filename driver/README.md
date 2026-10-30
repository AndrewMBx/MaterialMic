# driver/

Notes and experiments about a virtual microphone driver for Windows.

No driver is built here. Why it is hard:

- Windows only loads drivers signed through Microsoft. Submitting a driver for signing
  requires an EV code-signing certificate, which is paid.
- Without a signed driver, a user must enable Windows test-signing mode, which shows a
  watermark and can conflict with some anti-cheat software.

Existing signed virtual audio devices (such as VB-CABLE) are used instead. Experiments
with [VirtualDrivers/Virtual-Audio-Driver](https://github.com/VirtualDrivers/Virtual-Audio-Driver)
(MIT, with Microsoft sample code under MS-PL) belong here. If code from that project is
ever copied into this repository, its license and third-party notices must be included.

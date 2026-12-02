class ResourceDemo { static int run() { Meter meter = new Meter(); try (Lease lease = new Lease(meter)) { meter.units = 7; } finally { meter.units += 2; } return meter.units; } }
class Meter { int units; }
interface BusinessClose extends AutoCloseable { default void close() { mark(); } void mark(); }
class Lease implements BusinessClose { final Meter meter; Lease(Meter meter) { this.meter = meter; } public void mark() { meter.units += 4; } }

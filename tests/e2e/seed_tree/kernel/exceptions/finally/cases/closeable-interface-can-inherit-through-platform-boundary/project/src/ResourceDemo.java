class ResourceDemo { static int run() { Meter meter = new Meter(); try {
    BusinessClose lease = new Lease(meter);
    try { meter.units = 7; } finally {
        lease.close();
    }
} finally { meter.units += 2; } return meter.units; } }
class Meter { int units; }
interface BusinessClose { default void close() { mark(); } void mark(); }
class Lease implements BusinessClose { final Meter meter; Lease(Meter meter) { this.meter = meter; } public void mark() { meter.units += 4; } }

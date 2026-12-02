import java.time.LocalDate;
import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External private final Rates port;
    ExternalTypeDemo(Rates port) { this.port = port; }
    LocalDate label(LocalDate requested) {
        try { return port.lookup(requested); }
        catch (Unavailable failure) { return requested; }
    }
}
class Unavailable extends RuntimeException {}
class Rates { native LocalDate lookup(LocalDate requested) throws Unavailable; }
class Beans { static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Rates()); }

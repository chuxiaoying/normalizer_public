import java.math.BigDecimal;
import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External private final Rates port;
    ExternalTypeDemo(Rates port) { this.port = port; }
    BigDecimal label(BigDecimal price) { return port.lookup(price); }
}
class Rates {
    native BigDecimal lookup(BigDecimal value);
}
class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Rates());
}

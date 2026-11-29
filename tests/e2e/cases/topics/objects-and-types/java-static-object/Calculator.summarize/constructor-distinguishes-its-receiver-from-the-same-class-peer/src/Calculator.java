class Amount {
    int units;
    Amount(int units) { this.units = units; }
    Amount(Amount peer, boolean expedited) {
        peer.units += expedited ? 5 : 2;
        this.units = 3;
    }
}
class Calculator {
    static int summarize(boolean expedited) {
        Amount existing = new Amount(4);
        Amount shipment = new Amount(existing, expedited);
        return existing.units * 10 + shipment.units;
    }
}

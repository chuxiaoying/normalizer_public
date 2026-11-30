class Shipment {
    static native int manualReview(int provisional);
    static int quoted(boolean rush, boolean urgent, boolean onHold) {
        if (rush && urgent) return 9;
        if (rush && onHold) return 11;
        if (!rush) return 13;
        throw new RuntimeException("unpriced");
    }
    static int price(boolean $rush, boolean urgent, boolean onHold) {
        int charge = quoted($rush, urgent, onHold);
        if (charge == 11) return manualReview(charge);
        return charge;
    }
}

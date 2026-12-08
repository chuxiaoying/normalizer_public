class Shipment {
    static native int manualReview(int provisional);
    static int price(boolean $rush) {
        int freight = $rush ? 8 : 4;
        int handling = $rush ? 2 : 1;
        int total = freight + handling;
        if (total > 8) return manualReview(total);
        return total;
    }
}

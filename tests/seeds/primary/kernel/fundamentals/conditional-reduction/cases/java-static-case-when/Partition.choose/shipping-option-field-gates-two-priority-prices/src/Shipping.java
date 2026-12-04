record ShippingOption(boolean rush) {}

class Shipping {
    static int quote(ShippingOption box, boolean urgent, boolean held) {
        if (box.rush() && urgent) return 9;
        if (box.rush() && held) return 11;
        if (!box.rush()) return 13;
        throw new RuntimeException("unpriced");
    }
}

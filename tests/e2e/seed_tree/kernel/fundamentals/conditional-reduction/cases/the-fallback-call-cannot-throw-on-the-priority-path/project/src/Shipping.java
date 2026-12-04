class Shipping {
    private static int handlingFee(boolean priority) {
        if (priority) throw new IllegalArgumentException();
        return 4;
    }
    static int quote(boolean priority) {
        return priority ? 8 : handlingFee(priority);
    }
}

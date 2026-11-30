class Shipping {
    private static int handlingFee(boolean priority) {
        if (priority) return 8;
        return 4;
    }

    static int quote(boolean priority) {
        return priority ? handlingFee(priority) : 4;
    }
}

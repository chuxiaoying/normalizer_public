class Appeal {
    String reason;
}

class Notice {
    static String require(Appeal appeal, boolean approved) {
        if (approved) return "accepted";
        throw new IllegalArgumentException(appeal.reason);
    }
}

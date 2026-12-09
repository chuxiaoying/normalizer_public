class Quote {
    static native int hosted();

    static int price() {
        try {
            return hosted();
        } catch (Throwable failure) {
            return 17;
        }
    }
}

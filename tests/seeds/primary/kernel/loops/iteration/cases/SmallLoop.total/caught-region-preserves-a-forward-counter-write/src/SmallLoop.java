class SmallLoop {
    static int total() {
        int trips = 0;
        for (int i = 0; i < 3; i++) {
            try {
                i += 2;
            } catch (RuntimeException ignored) {
            }
            trips += 1;
        }
        return trips;
    }
}

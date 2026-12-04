class SmallLoop {
    static int total() {
        int trips = 0;
        for (int i = 0; i < 3; i++) {
            for (i = 3; i < 3; i++) {
                trips += 10;
            }
            trips += 1;
        }
        return trips;
    }
}

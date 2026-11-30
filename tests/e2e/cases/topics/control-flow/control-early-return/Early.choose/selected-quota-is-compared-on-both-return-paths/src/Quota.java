class Quota {
    static int assess(boolean urgent, int first, int second, int limit) {
        int reading = urgent ? first : second;
        if (reading == limit) {
            return 10;
        }
        return 5;
    }
}

class SmallLoop {
    static int total(boolean entered, boolean leave) {
        while (entered) {
            if (leave) return 7;
            break;
        }
        return 2;
    }
}

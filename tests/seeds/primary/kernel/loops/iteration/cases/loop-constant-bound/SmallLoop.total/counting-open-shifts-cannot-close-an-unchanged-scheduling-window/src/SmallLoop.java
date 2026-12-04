class SmallLoop {
    static int total(boolean schedulingOpen) {
        int shifts = 0;
        for (int day = 0; schedulingOpen; day++) {
            shifts += 1;
        }
        return shifts;
    }
}

class SwitchMode {
    static int classify(boolean express, boolean rejected) {
        int units = 1;
        switch (express ? 1 : 2) {
            case 1:
                try {
                    units = 3;
                    if (rejected) throw new IllegalArgumentException("rejected");
                    units = 8;
                } catch (IllegalArgumentException caught) {
                    units += 2;
                }
                units += 4;
                break;
            default:
                units = 20;
        }
        return units;
    }
}

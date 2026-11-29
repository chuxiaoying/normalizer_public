class SwitchMode {
    static int classify(boolean atCapacity) {
        short slot = 2;
        if (atCapacity) slot = 32767;
        int category;
        switch (slot++) {
            case 32767: category = 100000; break;
            default: category = 10;
        }
        return category + slot;
    }
}

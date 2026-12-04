class String {
    int priority;
}
class SwitchMode {
    static int classify(String mode) {
        switch (mode) {
            case "urgent": return 2;
            default: return 0;
        }
    }
}

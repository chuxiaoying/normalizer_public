import normalizer.intrinsics.N;
class TicketCode {
    static int readValid(boolean reserved) {
        @N.Nullable @normalizer.intrinsics.N.Nullable String code = reserved ? "A" : null;
        return code == null ? 0 : 17;
    }
}

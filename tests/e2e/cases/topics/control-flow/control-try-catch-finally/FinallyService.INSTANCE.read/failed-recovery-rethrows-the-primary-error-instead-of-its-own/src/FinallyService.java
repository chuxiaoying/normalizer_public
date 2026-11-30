class BackupUnavailable extends RuntimeException {}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    static int recover() {
        throw new BackupUnavailable();
    }

    int read(boolean fail) {
        try {
            if (fail) throw new RuntimeException("original");
            return 7;
        } catch (RuntimeException seen) {
            try {
                return recover();
            } catch (BackupUnavailable recoveryFailure) {
                throw seen;
            }
        }
    }
}

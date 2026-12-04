import normalizer.intrinsics.N;

class Probe {
    native int read(int value);
}

class RiskService {
    @N.External private final Probe probe;
    RiskService(Probe probe) { this.probe = probe; }

    int riskScore(int value) {
        int primary = probe.read(value);
        BackupReader.read(value + 1);
        return primary;
    }

    int readBackup(int value) {
        return probe.read(value);
    }
}

class Beans {
    static final RiskService ENTRY = new RiskService(new Probe());
    static final RiskService BACKUP = new RiskService(new Probe());
}

class BackupReader {
    static int read(int value) {
        return Beans.BACKUP.readBackup(value);
    }
}

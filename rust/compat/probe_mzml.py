"""Write small mzML files that each vary one property, to pin down how a reader behaves."""
import base64, struct, sys, zlib, random, math

def enc(vals, bits, z):
    raw = struct.pack('<%d%s' % (len(vals), 'd' if bits == 64 else 'f'), *vals)
    if z: raw = zlib.compress(raw)
    return base64.b64encode(raw).decode()

def bda(vals, bits, z, kind):
    acc = {'mz': ('MS:1000514', 'm/z array'), 'int': ('MS:1000515', 'intensity array')}[kind]
    b = '<cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/>' if bits == 64 else '<cvParam cvRef="MS" accession="MS:1000521" name="32-bit float"/>'
    c = '<cvParam cvRef="MS" accession="MS:1000574" name="zlib compression"/>' if z else '<cvParam cvRef="MS" accession="MS:1000576" name="no compression"/>'
    data = enc(vals, bits, z)
    return f'<binaryDataArray encodedLength="{len(data)}">{b}{c}<cvParam cvRef="MS" accession="{acc[0]}" name="{acc[1]}"/><binary>{data}</binary></binaryDataArray>'

def spectrum(i, rt, level, pol, mz, it, bits, z, unit):
    unitattr = 'unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"' if unit == 'min' else 'unitCvRef="UO" unitAccession="UO:0000010" unitName="second"'
    polp = '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>' if pol > 0 else '<cvParam cvRef="MS" accession="MS:1000129" name="negative scan"/>'
    return (f'<spectrum index="{i}" id="scan={i+1}" defaultArrayLength="{len(mz)}">'
            f'<cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="{level}"/>{polp}'
            f'<cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/>'
            f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt!r}" {unitattr}/></scan></scanList>'
            f'<binaryDataArrayList count="2">{bda(mz, bits, z, "mz")}{bda(it, bits, z, "int")}</binaryDataArrayList></spectrum>')

def write(path, specs, indexed=False):
    body = ''.join(specs)
    xml = ('<?xml version="1.0" encoding="utf-8"?>\n'
           + ('<indexedmzML xmlns="http://psi.hupo.org/ms/mzml">' if indexed else '')
           + '<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="2"><cv id="MS"/><cv id="UO"/></cvList>'
           + '<fileDescription><fileContent><cvParam cvRef="MS" accession="MS:1000579" name="MS1 spectrum"/></fileContent></fileDescription><softwareList count="1"><software id="s" version="1"/></softwareList>'
           + '<instrumentConfigurationList count="1"><instrumentConfiguration id="IC"/></instrumentConfigurationList>'
           + '<dataProcessingList count="1"><dataProcessing id="dp"><processingMethod order="0" softwareRef="s"/></dataProcessing></dataProcessingList>'
           + f'<run id="r" defaultInstrumentConfigurationRef="IC"><spectrumList count="{len(specs)}" defaultDataProcessingRef="dp">{body}</spectrumList></run></mzML>'
           + ('<indexList count="0"/></indexedmzML>' if indexed else ''))
    open(path, 'w').write(xml)

def run(path, bits=64, z=False, unit='min', pol=1, zeros=False, unsorted=False, shuffle_rt=False, ms2=True, indexed=False, seed=0):
    random.seed(seed)
    comps = [(195.0877, 2.0, 2e6), (304.2994, 3.5, 5e5), (195.0912, 2.02, 4e5)]
    specs = []; t = 0.0; i = 0; rts = []
    while t < 4.0:
        rts.append(t); t = round(t + 0.013, 6)
    if shuffle_rt:
        rts = rts[:5] + list(reversed(rts[5:12])) + rts[12:]
    for rt in rts:
        mz, it = [], []
        for (m, r, h) in comps:
            a = h * math.exp(-((rt - r) ** 2) / (2 * 0.05 ** 2))
            if a > 1: mz.append(m + random.uniform(-0.002, 0.002)); it.append(a)
        for _ in range(8):
            mz.append(random.uniform(100, 500)); it.append(random.uniform(5, 50) if not zeros else random.choice([0.0, random.uniform(5, 50)]))
        order = sorted(range(len(mz)), key=lambda k: mz[k])
        if unsorted: order = order[::-1]
        mz = [mz[k] for k in order]; it = [it[k] for k in order]
        tv = rt if unit == 'min' else rt * 60.0
        specs.append(spectrum(i, tv, 1, pol, mz, it, bits, z, unit)); i += 1
        if ms2 and int(rt * 1000) % 3 == 0:
            specs.append(spectrum(i, tv, 2, pol, [60.0, 120.5, 195.0877], [10.0, 20.0, 30.0], bits, z, unit)); i += 1
    write(path, specs, indexed)

probes = {
    'p01_f64_raw_min': {},
    'p02_f32_zlib_sec': dict(bits=32, z=True, unit='sec'),
    'p03_negative': dict(pol=-1),
    'p04_zero_intensities': dict(zeros=True),
    'p05_unsorted_mz': dict(unsorted=True),
    'p06_rt_out_of_order': dict(shuffle_rt=True),
    'p07_indexed_f32_raw': dict(bits=32, indexed=True),
    'p08_ms1_only_zlib_f64': dict(ms2=False, z=True),
}
for name, kw in probes.items():
    run(f'{sys.argv[1]}/{name}.mzML', seed=hash(name) % 1000, **kw)
print('\n'.join(probes))

"""Synthetic same-pin source migration controls; no benchmark execution."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import check_dataset_provenance as provenance
from scripts import sync_ecosystem_lock as ecosystem

PIN = 'dc2dadfdbb98eb1b4259604789abd640aa3b693e'
CANONICAL = 'asreview/synergy-dataset'
MIRROR = 'edithatogo/synergy-dataset'


class SynergyCanonicalSourceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.passport = dict(
            schema_version='org.searchright.integration-passport.v1',
            integration_id='synergy-screening-benchmark', repository=CANONICAL,
            revision=PIN, canonical_upstream=None, local_fork_role='original',
            default_branch='master', code_license='CC0-1.0', content_license='CC0-1.0',
            default_network=False, default_external_writes=False,
            default_telemetry=False, automatic_revision_updates=False,
            allowed_capabilities=['dataset_read', 'benchmark_report_write'],
            claim_boundary='SYNERGY is a benchmark upstream; no performance claims.',
        )
        self.upstream = dict(name='SYNERGY', canonical_repository=CANONICAL,
                             local_fork=MIRROR, local_revision=PIN,
                             local_fork_role='mirror_or_patch_carrier_only',
                             labels_may_enter_prompts=False)
        self.passport_path = self.root / 'integration/passports/synergy-screening-benchmark.json'
        self.manifest_path = self.root / 'benchmarks/methodology/manifest.json'
        self.index_path = self.root / 'integration/passports/index.json'

    def write_json(self, path, value):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(value), encoding='utf-8')

    def receipt(self):
        self.write_json(self.passport_path, self.passport)
        self.write_json(self.manifest_path, {'external_upstreams': [self.upstream]})
        with patch.object(provenance, 'SYNERGY_PASSPORT', self.passport_path), patch.object(provenance, 'MANIFEST', self.manifest_path):
            return provenance.check_dataset_provenance()

    def test_direct_canonical_reference_preserves_provenance(self):
        self.assertEqual(self.receipt()['status'], 'passed')

    def test_mirror_no_longer_active(self):
        self.passport.update(repository=MIRROR, local_fork_role='mirror',
                             canonical_upstream={'repository': CANONICAL, 'default_branch': 'master'})
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_explicit_absence_of_parent_is_required(self):
        del self.passport['canonical_upstream']
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_invalid_pin_is_rejected(self):
        self.passport['revision'] = 'master'
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_missing_historical_mirror_revision_is_rejected(self):
        del self.upstream['local_revision']
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_labels_cannot_enter_prompts(self):
        self.upstream['labels_may_enter_prompts'] = True
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_licence_cannot_silently_change(self):
        self.passport['content_license'] = 'NOASSERTION'
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_network_cannot_be_enabled(self):
        self.passport['default_network'] = True
        self.assertEqual(self.receipt()['status'], 'failed')

    def test_ecosystem_lock_uses_canonical_index_and_retains_historical_pin(self):
        self.write_json(self.manifest_path, {'external_upstreams': [self.upstream]})
        repos = ['edithatogo/citeweft', 'edithatogo/sourceright', 'edithatogo/standards_check', 'edithatogo/repository-standards']
        entries = [{'repository': repo, 'revision': 'a' * 40, 'path': 'fixture.json'} for repo in repos]
        entries.append({'repository': CANONICAL, 'integration_id': 'synergy-screening-benchmark', 'revision': 'b' * 40, 'path': 'synergy.json'})
        self.write_json(self.index_path, {'passports': entries})
        (self.root / 'Cargo.toml').write_text('[workspace.package]\nversion = "0.1.0"\nrust-version = "1.90"\n[workspace.dependencies]\nrmcp = { version = "1.0" }\n', encoding='utf-8')
        self.write_json(self.root / 'contracts/schema-catalog.json', {})
        self.write_json(self.root / 'release/public-packages.json', {})
        with patch.object(ecosystem, 'ROOT', self.root):
            component = next(x for x in ecosystem.build()['components'] if x['id'] == 'screening-benchmark')
        self.assertEqual(component['reference_repository'], CANONICAL)
        self.assertEqual(component['reference_revision'], 'b' * 40)
        self.assertEqual(component['local_fork'], MIRROR)
        self.assertEqual(component['local_revision'], PIN)
        self.assertEqual(component['run_pin'], 'required_per_benchmark_receipt')


if __name__ == '__main__':
    unittest.main()
